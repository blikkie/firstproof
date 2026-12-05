import { afterEach, describe, expect, it, vi } from 'vitest';
import { FilmstripController } from '../controllers/FilmstripController';
import {
  type FileSystemDirectoryHandleExtended,
  FolderIntake,
  type PhotoFileEntry,
} from '../FolderIntake';
import { PhotoLoaderService } from '../services/PhotoLoaderService';
import type { WasmBridge } from '../WasmBridge';

describe('Folder and Photo Intake Processing', () => {
  describe('isSupportedExtension', () => {
    it('accepts standard RAW camera extensions case-insensitively', () => {
      const valid = [
        'photo.dng',
        'PHOTO.DNG',
        'DSC_0001.NEF',
        '_MG_1234.CR2',
        '_MG_5678.CR3',
        'image.ARW',
        'test.orf',
        'test.rw2',
        'test.pef',
        'test.raf',
      ];
      for (const f of valid) {
        expect(FolderIntake.isSupportedExtension(f)).toBe(true);
      }
    });

    it('accepts standard raster image formats', () => {
      expect(FolderIntake.isSupportedExtension('photo.jpg')).toBe(true);
      expect(FolderIntake.isSupportedExtension('photo.JPEG')).toBe(true);
      expect(FolderIntake.isSupportedExtension('render.png')).toBe(true);
      expect(FolderIntake.isSupportedExtension('web.webp')).toBe(true);
      expect(FolderIntake.isSupportedExtension('web.WEBP')).toBe(true);
      expect(FolderIntake.isSupportedExtension('scan.tif')).toBe(true);
      expect(FolderIntake.isSupportedExtension('scan.tiff')).toBe(true);
    });

    it('distinguishes RAW camera captures from raster formats via isRawExtension', () => {
      expect(FolderIntake.isRawExtension('photo.dng')).toBe(true);
      expect(FolderIntake.isRawExtension('capture.CR3')).toBe(true);
      expect(FolderIntake.isRawExtension('legacy.raw')).toBe(true);
      expect(FolderIntake.isRawExtension('image.ARW')).toBe(true);

      expect(FolderIntake.isRawExtension('photo.png')).toBe(false);
      expect(FolderIntake.isRawExtension('photo.jpg')).toBe(false);
      expect(FolderIntake.isRawExtension('photo.jpeg')).toBe(false);
      expect(FolderIntake.isRawExtension('graphic.webp')).toBe(false);
      expect(FolderIntake.isRawExtension('scan.tiff')).toBe(false);
    });

    it('rejects unsupported extensions', () => {
      expect(FolderIntake.isSupportedExtension('video.mp4')).toBe(false);
      expect(FolderIntake.isSupportedExtension('metadata.xmp')).toBe(false);
      expect(FolderIntake.isSupportedExtension('document.pdf')).toBe(false);
      expect(FolderIntake.isSupportedExtension('no_ext')).toBe(false);
    });
  });

  describe('processFileList', () => {
    it('processes FileList and filters out unsupported files', () => {
      const mockFiles = [
        new File(['data'], 'IMG_0002.DNG', { type: 'image/x-adobe-dng' }),
        new File(['data'], 'notes.txt', { type: 'text/plain' }),
        new File(['data'], 'IMG_0001.JPG', { type: 'image/jpeg' }),
      ];

      // Create a mock FileList object
      const fileList = {
        0: mockFiles[0],
        1: mockFiles[1],
        2: mockFiles[2],
        length: 3,
        item: (index: number) => mockFiles[index] || null,
        [Symbol.iterator]: function* () {
          yield* mockFiles;
        },
      } as unknown as FileList;

      const entries = FolderIntake.processFileList(fileList);

      // Only supported files remain, sorted numerically / naturally by name
      expect(entries).toHaveLength(2);
      expect(entries[0].name).toBe('IMG_0001.JPG');
      expect(entries[1].name).toBe('IMG_0002.DNG');
      expect(entries[0].dirHandle).toBeUndefined();
    });
  });

  describe('processDirectoryHandle & getEntryFile Lazy Folder Scanning', () => {
    it('scans directory entries without eagerly calling getFile() and resolves File on demand', async () => {
      const mockFileA = new File(['rawA'], 'DSC_0001.DNG', {
        type: 'image/x-adobe-dng',
      });
      const mockFileB = new File(['jpgB'], 'DSC_0002.JPG', {
        type: 'image/jpeg',
      });
      const getFileA = vi.fn().mockResolvedValue(mockFileA);
      const getFileB = vi.fn().mockResolvedValue(mockFileB);

      const handleA = { kind: 'file', name: 'DSC_0001.DNG', getFile: getFileA };
      const handleB = { kind: 'file', name: 'DSC_0002.JPG', getFile: getFileB };
      const handleXmp = {
        kind: 'file',
        name: 'DSC_0001.xmp',
        getFile: vi.fn(),
      };

      const subDir = {
        kind: 'directory',
        name: '2026-01',
        async *values() {
          yield handleA as unknown as FileSystemHandle;
        },
      } as unknown as FileSystemDirectoryHandleExtended;

      const rootDir = {
        kind: 'directory',
        name: 'Lightroom',
        queryPermission: vi.fn().mockResolvedValue('granted'),
        async *values() {
          yield handleB as unknown as FileSystemHandle;
          yield handleXmp as unknown as FileSystemHandle;
          yield subDir as unknown as FileSystemHandle;
        },
      } as unknown as FileSystemDirectoryHandleExtended;

      const progressCalls: Array<[number, string]> = [];
      const entries = await FolderIntake.processDirectoryHandle(
        rootDir,
        (count, name) => progressCalls.push([count, name]),
      );

      expect(entries.map((e) => e.name)).toEqual([
        'DSC_0001.DNG',
        'DSC_0002.JPG',
      ]);
      expect(getFileA).not.toHaveBeenCalled();
      expect(getFileB).not.toHaveBeenCalled();
      expect(progressCalls[0]).toEqual([0, 'Lightroom']);
      expect(progressCalls).toContainEqual([1, 'Lightroom']);

      const resolved = await FolderIntake.getEntryFile(entries[0]);
      expect(resolved).toBe(mockFileA);
      expect(getFileA).toHaveBeenCalledTimes(1);
    });

    it('throws a clear permission error when directory access is denied', async () => {
      const deniedDir = {
        kind: 'directory',
        name: 'Lightroom',
        queryPermission: vi.fn().mockResolvedValue('denied'),
        requestPermission: vi.fn().mockResolvedValue('denied'),
      } as unknown as FileSystemDirectoryHandleExtended;

      await expect(
        FolderIntake.processDirectoryHandle(deniedDir),
      ).rejects.toThrow('Permission denied to read folder "Lightroom"');
    });
  });

  describe('FilmstripController Stale Thumbnail Cancellation', () => {
    it('discards suspended thumbnail loads after loadPhotos() switches shoots and clears prewarmed cache', async () => {
      document.body.innerHTML = `<div id="filmstrip-scroll"></div><span id="filmstrip-count"></span>`;
      const container = document.getElementById(
        'filmstrip-scroll',
      ) as HTMLElement;
      const countBadge = document.getElementById('filmstrip-count');

      let resolveOldFile!: (file: File) => void;
      const pendingOldFile = new Promise<File>((resolve) => {
        resolveOldFile = resolve;
      });

      const oldEntry = {
        name: 'OLD_0001.DNG',
        handle: {
          kind: 'file',
          name: 'OLD_0001.DNG',
          getFile: () => pendingOldFile,
        } as unknown as FileSystemFileHandle,
      };
      const newEntry = {
        name: 'NEW_0001.JPG',
        file: new File(['new'], 'NEW_0001.JPG', { type: 'image/jpeg' }),
      };

      const mockLoaderService = {
        clearPrewarmed: vi.fn(),
        decodeImageBytes: vi.fn().mockReturnValue({
          imageSlice: new Uint8Array([0xff, 0xd8, 0xff]),
          preview: { width: 100, height: 100, metadata: { orientation: 1 } },
        }),
      } as unknown as PhotoLoaderService;

      const controller = new FilmstripController(
        container,
        countBadge,
        null,
        {} as WasmBridge,
        mockLoaderService,
        { onSelectPhoto: vi.fn() },
      );

      controller.loadPhotos([oldEntry]);
      const inFlightThumb = controller.loadThumbnailForCard(0);

      // User immediately opens another folder before OLD_0001.DNG resolves getFile()
      controller.loadPhotos([newEntry]);
      expect(mockLoaderService.clearPrewarmed).toHaveBeenCalledTimes(2);
      expect(countBadge?.innerText).toBe('1 Photo Loaded');

      // Resolve the old suspended file; stale load must not populate NEW_0001.JPG card
      resolveOldFile(
        new File(['old'], 'OLD_0001.DNG', { type: 'image/x-adobe-dng' }),
      );
      await inFlightThumb;

      const card0 = document.getElementById('thumb-card-0');
      expect(card0?.querySelector('img')).toBeNull();
      expect(card0?.textContent).toContain('NEW_0001.JPG');
      controller.dispose();
    });
  });

  describe('PhotoLoaderService Single-Decode RAW Pipeline', () => {
    afterEach(() => {
      vi.unstubAllGlobals();
    });

    it('decodeInWorker skips decodeImageBytes and only invokes decodeRawLinear once for RAW files', async () => {
      const linearData = new Uint16Array([100, 200, 300, 400]);
      const mockMetadata = {
        camera_make: 'Canon',
        camera_model: 'EOS 5D Mark III',
        iso: 400,
      };
      const mockBridge = {
        decodeRawLinear: vi.fn().mockReturnValue({
          res: {
            linear_offset: 64,
            linear_len: linearData.byteLength,
            width: 2880,
            height: 1920,
            is_linear: true,
            metadata: mockMetadata,
          },
          linearData,
        }),
        decodeRawFullLinear: vi.fn(),
        decodeImageBytes: vi.fn(),
      } as unknown as WasmBridge;

      const loader = new PhotoLoaderService(mockBridge);
      const buffer = new Uint8Array([1, 2, 3, 4]).buffer;

      const payload = await loader.decodeInWorker(
        buffer,
        '_MG_3731.dng',
        false,
      );

      expect(mockBridge.decodeRawLinear).toHaveBeenCalledTimes(1);
      expect(mockBridge.decodeImageBytes).not.toHaveBeenCalled();
      expect(payload.linearData).toBe(linearData);
      expect(payload.linearW).toBe(2880);
      expect(payload.linearH).toBe(1920);
      expect(payload.imageSlice.byteLength).toBe(0);
      expect(payload.preview.width).toBe(2880);
      expect(payload.preview.height).toBe(1920);
      expect(payload.preview.metadata).toEqual(mockMetadata);
    });

    it('prewarmPhoto caches RAW linear frame with null imgBitmap and serves loadPhotoFrame hit cleanly', async () => {
      const linearData = new Uint16Array([10, 20, 30, 40]);
      const mockCreateImageBitmap = vi.fn();
      vi.stubGlobal('createImageBitmap', mockCreateImageBitmap);

      const mockBridge = {
        decodeRawLinear: vi.fn().mockReturnValue({
          res: {
            linear_offset: 64,
            linear_len: linearData.byteLength,
            width: 1600,
            height: 1067,
            is_linear: true,
            metadata: { camera_make: 'Canon', orientation: 1 },
          },
          linearData,
        }),
        decodeImageBytes: vi.fn(),
      } as unknown as WasmBridge;

      const loader = new PhotoLoaderService(mockBridge);
      const entry = {
        name: '_MG_1422.dng',
        file: new File([new Uint8Array([1, 2, 3, 4])], '_MG_1422.dng', {
          type: 'image/x-adobe-dng',
        }),
      };

      await loader.prewarmPhoto(2, entry);

      expect(mockCreateImageBitmap).not.toHaveBeenCalled();
      const prewarmed = loader.getPrewarmed(2);
      expect(prewarmed).toBeDefined();
      expect(prewarmed?.imgBitmap).toBeNull();
      expect(prewarmed?.linearData).toBe(linearData);

      const frame = await loader.loadPhotoFrame(entry, true, 2);
      expect(frame.isPrewarmedHit).toBe(true);
      expect(frame.imgBitmap).toBeNull();
      expect(frame.linearData).toBe(linearData);
      expect(frame.linearW).toBe(1600);
      expect(frame.linearH).toBe(1067);

      expect(() => loader.clearPrewarmed()).not.toThrow();
    });

    it('decodeInWorker falls back to decodeImageBytes when decodeRawLinear throws on a RAW file', async () => {
      const fallbackPreview = {
        preview_offset: 0,
        preview_len: 3,
        width: 800,
        height: 600,
        is_jpeg: true,
        metadata: { camera_make: 'Canon' },
      };
      const fallbackSlice = new Uint8Array([0xff, 0xd8, 0xff]);
      const mockBridge = {
        decodeRawLinear: vi.fn().mockImplementation(() => {
          throw new Error('corrupt sensor block');
        }),
        decodeImageBytes: vi.fn().mockReturnValue({
          preview: fallbackPreview,
          imageSlice: fallbackSlice,
        }),
      } as unknown as WasmBridge;

      const loader = new PhotoLoaderService(mockBridge);
      const payload = await loader.decodeInWorker(
        new Uint8Array([5, 6, 7]).buffer,
        'broken.dng',
        false,
      );

      expect(mockBridge.decodeRawLinear).toHaveBeenCalledTimes(1);
      expect(mockBridge.decodeImageBytes).toHaveBeenCalledTimes(1);
      expect(payload.preview).toEqual(fallbackPreview);
      expect(payload.imageSlice).toEqual(fallbackSlice);
      expect(payload.linearData).toBeUndefined();
    });

    it('preserves XMP collections when saving sidecar edits from Web', async () => {
      const collections = [{ album_name: 'Kyoto Monochrome', position: 3 }];
      const mockBridge = {
        parseXmp: vi.fn().mockReturnValue({
          rating: 4,
          status: 'Pick',
          edits: { exposure: 0.5 },
          collections,
        }),
        generateXmp: vi.fn().mockReturnValue('<xmp />'),
      } as unknown as WasmBridge;

      const loader = new PhotoLoaderService(mockBridge);
      const entry: PhotoFileEntry = {
        name: 'IMG_001.CR2',
        file: new File([new Uint8Array([1, 2])], 'IMG_001.CR2'),
      };

      // Seed localStorage sidecar so loadSidecar reads it cleanly
      localStorage.setItem('fp_xmp_IMG_001.CR2', '<xmp>seed</xmp>');
      const record = await loader.loadPhotoRecord(entry, true);
      expect(record.collections).toEqual(collections);

      record.rating = 5;
      await loader.autoSaveSidecar(entry, record);

      expect(mockBridge.generateXmp).toHaveBeenCalledWith(
        expect.objectContaining({
          rating: 5,
          collections,
        }),
      );
      localStorage.removeItem('fp_xmp_IMG_001.CR2');
    });
  });
});
