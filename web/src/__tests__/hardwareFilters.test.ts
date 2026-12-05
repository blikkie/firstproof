import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  FilmstripController,
  type FilmstripDelegate,
} from '../controllers/FilmstripController';
import type { PhotoFileEntry } from '../FolderIntake';
import type { PhotoLoaderService } from '../services/PhotoLoaderService';
import { formatCameraDisplayName } from '../utils/metadataHeader';
import type { WasmBridge } from '../WasmBridge';

describe('Story 5.3 Hardware Filtering & Grid Format Triage (Web)', () => {
  let container: HTMLElement;
  let countBadge: HTMLElement;
  let emptyState: HTMLElement;
  let mockBridge: WasmBridge;
  let mockLoader: PhotoLoaderService;

  beforeEach(() => {
    document.body.innerHTML = '';
    container = document.createElement('div');
    countBadge = document.createElement('span');
    emptyState = document.createElement('div');
    document.body.append(container, countBadge, emptyState);

    mockBridge = {} as WasmBridge;
    mockLoader = {
      clearPrewarmed: vi.fn(),
    } as unknown as PhotoLoaderService;
  });

  afterEach(() => {
    document.body.innerHTML = '';
  });

  describe('formatCameraDisplayName parity with Rust engine', () => {
    it('avoids duplicating camera make when already included in model', () => {
      expect(formatCameraDisplayName('Canon', 'Canon EOS 5D Mark IV')).toBe(
        'Canon EOS 5D Mark IV',
      );
      expect(formatCameraDisplayName('canon', 'Canon EOS R5')).toBe(
        'Canon EOS R5',
      );
    });

    it('combines make and model when model omits make', () => {
      expect(formatCameraDisplayName('Sony', 'ILCE-7M4')).toBe('Sony ILCE-7M4');
      expect(formatCameraDisplayName('FUJIFILM', 'X100V')).toBe(
        'FUJIFILM X100V',
      );
    });

    it('handles missing or whitespace-only make/model gracefully', () => {
      expect(formatCameraDisplayName(null, 'Pixel 8 Pro')).toBe('Pixel 8 Pro');
      expect(formatCameraDisplayName('Leica', '   ')).toBe('Leica');
      expect(formatCameraDisplayName('  ', null)).toBeNull();
      expect(formatCameraDisplayName(undefined, undefined)).toBeNull();
    });
  });

  describe('FilmstripController RAW Only and Camera filtering', () => {
    const entries: PhotoFileEntry[] = [
      { name: 'IMG_0001.CR2' },
      { name: 'IMG_0002.JPG' },
      { name: 'DSC_0003.ARW' },
      { name: 'PXL_0004.JPG' },
      { name: 'DSCF0005.RAF' },
    ];

    it('filters out non-RAW files in RAW Only mode while keeping card indices stable', () => {
      const onSelectPhoto = vi.fn();
      const onFilterStateChanged = vi.fn();
      const delegate: FilmstripDelegate = {
        onSelectPhoto,
        onFilterStateChanged,
      };
      const controller = new FilmstripController(
        container,
        countBadge,
        emptyState,
        mockBridge,
        mockLoader,
        delegate,
      );

      controller.loadPhotos(entries);
      expect(countBadge.innerText).toBe('5 Photos Loaded');
      expect(controller.getVisibleCount()).toBe(5);
      expect(controller.getVisibleIndices()).toEqual([0, 1, 2, 3, 4]);

      controller.setRawOnlyFilter(true);
      expect(controller.getVisibleCount()).toBe(3);
      expect(controller.getVisibleIndices()).toEqual([0, 2, 4]);
      expect(countBadge.innerText).toBe('3 of 5 Photos');

      expect(
        document.getElementById('thumb-card-1')?.classList.contains('hidden'),
      ).toBe(true);
      expect(
        document.getElementById('thumb-card-0')?.classList.contains('hidden'),
      ).toBe(false);
      expect(onFilterStateChanged).toHaveBeenLastCalledWith(3, 5, []);
    });

    it('skips hidden cards during selectNext and selectPrevious navigation', () => {
      const onSelectPhoto = vi.fn();
      const controller = new FilmstripController(
        container,
        countBadge,
        emptyState,
        mockBridge,
        mockLoader,
        { onSelectPhoto },
      );

      controller.loadPhotos(entries);
      controller.setRawOnlyFilter(true);
      onSelectPhoto.mockClear();

      // Active is 0 (IMG_0001.CR2), next visible should jump directly to 2 (DSC_0003.ARW)
      controller.selectNext();
      expect(onSelectPhoto).toHaveBeenCalledWith(2, true, false);

      controller.selectIndex(2, false, false);
      onSelectPhoto.mockClear();
      controller.selectPrevious();
      expect(onSelectPhoto).toHaveBeenCalledWith(0, true, false);
    });

    it('re-anchors active photo to first visible frame when filter hides the active photo without overwriting activeIdx prematurely', () => {
      let controller!: FilmstripController;
      let observedPrevIdxOnSelect = -1;
      const onSelectPhoto = vi.fn(
        (idx: number, center: boolean, keepMulti: boolean) => {
          observedPrevIdxOnSelect = controller.getActiveIndex();
          controller.selectIndex(idx, center, keepMulti);
        },
      );
      const onClearSelection = vi.fn();
      controller = new FilmstripController(
        container,
        countBadge,
        emptyState,
        mockBridge,
        mockLoader,
        { onSelectPhoto, onClearSelection },
      );

      controller.loadPhotos(entries);
      controller.selectIndex(1, false, false); // IMG_0002.JPG
      onSelectPhoto.mockClear();

      controller.setRawOnlyFilter(true);
      expect(observedPrevIdxOnSelect).toBe(1);
      expect(controller.getActiveIndex()).toBe(0);
      expect(onSelectPhoto).toHaveBeenCalledWith(0, true, false);
      expect(onClearSelection).not.toHaveBeenCalled();

      // Filtering to an unmatched camera empties visible indices and notifies onClearSelection
      controller.setCameraFilter('Leica M11');
      expect(controller.getVisibleCount()).toBe(0);
      expect(controller.getActiveIndex()).toBe(-1);
      expect(onClearSelection).toHaveBeenCalledTimes(1);
    });

    it('aggregates camera counts sorted descending and composes camera + RAW Only filters', () => {
      const onSelectPhoto = vi.fn();
      const onFilterStateChanged = vi.fn();
      const controller = new FilmstripController(
        container,
        countBadge,
        emptyState,
        mockBridge,
        mockLoader,
        { onSelectPhoto, onFilterStateChanged },
      );

      controller.loadPhotos(entries);
      controller.setEntryCameraName(0, 'Canon EOS 5D');
      controller.setEntryCameraName(1, 'Canon EOS 5D');
      controller.setEntryCameraName(2, 'Sony ILCE-7M4');
      controller.setEntryCameraName(3, 'Google Pixel 8 Pro');
      controller.setEntryCameraName(4, 'Fujifilm X100V');

      expect(controller.getCameraCounts()).toEqual([
        { cameraName: 'Canon EOS 5D', count: 2 },
        { cameraName: 'Fujifilm X100V', count: 1 },
        { cameraName: 'Google Pixel 8 Pro', count: 1 },
        { cameraName: 'Sony ILCE-7M4', count: 1 },
      ]);

      controller.setCameraFilter('Canon EOS 5D');
      expect(controller.getVisibleIndices()).toEqual([0, 1]);
      expect(countBadge.innerText).toBe('2 of 5 Photos');

      // Enabling RAW Only drops IMG_0002.JPG, leaving only IMG_0001.CR2 for Canon EOS 5D
      controller.setRawOnlyFilter(true);
      expect(controller.getVisibleIndices()).toEqual([0]);
      expect(countBadge.innerText).toBe('1 of 5 Photos');
      expect(controller.getCameraCounts()).toEqual([
        { cameraName: 'Canon EOS 5D', count: 1 },
        { cameraName: 'Fujifilm X100V', count: 1 },
        { cameraName: 'Sony ILCE-7M4', count: 1 },
      ]);
    });
  });
});
