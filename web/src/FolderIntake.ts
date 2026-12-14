interface FileSystemHandlePermissionDescriptor {
  mode?: 'read' | 'readwrite';
}

export interface FileSystemDirectoryHandleExtended
  extends FileSystemDirectoryHandle {
  queryPermission?(
    descriptor?: FileSystemHandlePermissionDescriptor,
  ): Promise<PermissionState>;
  requestPermission?(
    descriptor?: FileSystemHandlePermissionDescriptor,
  ): Promise<PermissionState>;
  values(): AsyncIterableIterator<
    FileSystemFileHandle | FileSystemDirectoryHandle
  >;
}

export interface PhotoFileEntry {
  name: string;
  relativePath?: string;
  file?: File;
  handle?: FileSystemFileHandle;
  dirHandle?: FileSystemDirectoryHandleExtended;
}

const NATURAL_COLLATOR = new Intl.Collator(undefined, {
  numeric: true,
  sensitivity: 'base',
});

function comparePhotoEntries(a: PhotoFileEntry, b: PhotoFileEntry): number {
  return NATURAL_COLLATOR.compare(
    a.relativePath ?? a.name,
    b.relativePath ?? b.name,
  );
}

export type FolderScanProgressCallback = (
  foundCount: number,
  folderName: string,
) => void;

export class FolderIntake {
  private static RAW_SENSOR_EXTENSIONS = new Set([
    'cr2',
    'cr3',
    'nef',
    'arw',
    'dng',
    'rw2',
    'orf',
    'pef',
    'raf',
    'raw',
  ]);

  private static SUPPORTED_EXTENSIONS = new Set([
    'cr2',
    'cr3',
    'nef',
    'arw',
    'dng',
    'rw2',
    'orf',
    'pef',
    'raf',
    'raw',
    'jpg',
    'jpeg',
    'png',
    'tif',
    'tiff',
    'webp',
  ]);

  public static isSupportedExtension(filename: string): boolean {
    const ext = filename.split('.').pop()?.toLowerCase() || '';
    return FolderIntake.SUPPORTED_EXTENSIONS.has(ext);
  }

  public static isRawExtension(filename: string): boolean {
    const ext = filename.split('.').pop()?.toLowerCase() || '';
    return FolderIntake.RAW_SENSOR_EXTENSIONS.has(ext);
  }

  private static IGNORED_DIRS = new Set([
    'node_modules',
    '.git',
    '__MACOSX',
    '$RECYCLE.BIN',
    'target',
    'dist',
    'pkg',
  ]);

  /**
   * Resolves a PhotoFileEntry's `File` on demand from memory or its FileSystemFileHandle,
   * avoiding opening thousands of simultaneous file handles during directory scans.
   */
  public static async getEntryFile(entry: PhotoFileEntry): Promise<File> {
    if (entry.file) return entry.file;
    if (entry.handle) {
      return await entry.handle.getFile();
    }
    throw new Error(`No file or handle available for ${entry.name}`);
  }

  private static async scanDirectoryHandle(
    dirHandle: FileSystemDirectoryHandleExtended,
    onProgress?: FolderScanProgressCallback,
    depth = 0,
    counter = { count: 0 },
    relPrefix = '',
  ): Promise<PhotoFileEntry[]> {
    const entries: PhotoFileEntry[] = [];
    if (depth > 8) return entries;

    for await (const entry of dirHandle.values()) {
      if (
        entry.kind === 'file' &&
        FolderIntake.isSupportedExtension(entry.name)
      ) {
        const fileHandle = entry as FileSystemFileHandle;
        const relativePath = relPrefix
          ? `${relPrefix}/${entry.name}`
          : entry.name;
        entries.push({
          name: entry.name,
          relativePath,
          handle: fileHandle,
          dirHandle: dirHandle,
        });
        counter.count++;
        if (counter.count === 1 || counter.count % 25 === 0) {
          onProgress?.(counter.count, dirHandle.name);
        }
        if (counter.count % 200 === 0) {
          await new Promise<void>((r) => setTimeout(r, 0));
        }
      } else if (
        entry.kind === 'directory' &&
        !entry.name.startsWith('.') &&
        !FolderIntake.IGNORED_DIRS.has(entry.name)
      ) {
        try {
          const subDir = entry as FileSystemDirectoryHandleExtended;
          const nextPrefix = relPrefix
            ? `${relPrefix}/${entry.name}`
            : entry.name;
          const subEntries = await FolderIntake.scanDirectoryHandle(
            subDir,
            onProgress,
            depth + 1,
            counter,
            nextPrefix,
          );
          entries.push(...subEntries);
        } catch (e) {
          console.warn(
            `[FolderIntake] Could not scan directory ${entry.name}:`,
            e,
          );
        }
      }
    }
    return entries;
  }

  // Tier 1: Modern File System Access API
  public static async openDirectoryPicker(
    onProgress?: FolderScanProgressCallback,
  ): Promise<{
    entries: PhotoFileEntry[];
    dirHandle?: FileSystemDirectoryHandleExtended;
    cancelled?: boolean;
  }> {
    const isSupported = 'showDirectoryPicker' in window;
    console.log(
      `[FolderIntake] openDirectoryPicker called (showDirectoryPicker supported: ${isSupported})`,
    );

    if (isSupported) {
      try {
        const win = window as Window & {
          showDirectoryPicker?: () => Promise<FileSystemDirectoryHandleExtended>;
        };
        const dirHandle = await win.showDirectoryPicker?.();
        if (!dirHandle) return { entries: [], cancelled: false };
        onProgress?.(0, dirHandle.name);
        const entries = await FolderIntake.scanDirectoryHandle(
          dirHandle,
          onProgress,
        );

        // Sort by name
        entries.sort(comparePhotoEntries);
        console.log(
          `[FolderIntake] Loaded ${entries.length} photos from directory: ${dirHandle.name}`,
        );
        if (entries.length > 0) {
          await FolderIntake.saveRecentDirHandle(dirHandle);
        }
        return { entries, dirHandle, cancelled: false };
      } catch (err: unknown) {
        if (err instanceof Error && err.name === 'AbortError') {
          return { entries: [], cancelled: true };
        }
        console.warn('[FolderIntake] showDirectoryPicker failed:', err);
        return { entries: [], cancelled: false };
      }
    }
    return { entries: [], cancelled: false };
  }

  // IndexedDB Store for persisting FileSystemDirectoryHandle across browser restarts
  private static async getIDB(): Promise<IDBDatabase> {
    return new Promise((resolve, reject) => {
      const request = indexedDB.open('firstproof_db', 2);
      request.onupgradeneeded = () => {
        const db = request.result;
        if (!db.objectStoreNames.contains('handles')) {
          db.createObjectStore('handles', { keyPath: 'id' });
        }
      };
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
  }

  public static async saveRecentDirHandle(
    dirHandle: FileSystemDirectoryHandleExtended,
  ): Promise<void> {
    try {
      if (dirHandle?.name) {
        localStorage.setItem('fp_recent_folder_name', dirHandle.name);
      }
      const db = await FolderIntake.getIDB();
      const tx = db.transaction('handles', 'readwrite');
      const store = tx.objectStore('handles');
      const req = store.put({
        id: 'recent_dir',
        handle: dirHandle,
        name: dirHandle.name,
      });
      req.onsuccess = () =>
        console.log(
          `[FolderIntake] Persisted recent directory handle to IndexedDB: ${dirHandle.name}`,
        );
      req.onerror = (e) =>
        console.warn('[FolderIntake] Failed to persist directory handle:', e);
    } catch (err) {
      console.warn('[FolderIntake] IndexedDB save error:', err);
    }
  }

  public static async getRecentDirHandle(): Promise<{
    dirHandle: FileSystemDirectoryHandleExtended;
    name: string;
  } | null> {
    try {
      const storedName =
        localStorage.getItem('fp_recent_folder_name') || 'shoot';
      const db = await FolderIntake.getIDB();
      return new Promise((resolve) => {
        const tx = db.transaction('handles', 'readonly');
        const req = tx.objectStore('handles').get('recent_dir');
        req.onsuccess = () => {
          if (req.result?.handle) {
            resolve({
              dirHandle: req.result.handle,
              name: req.result.name || storedName,
            });
          } else {
            resolve(null);
          }
        };
        req.onerror = () => resolve(null);
      });
    } catch (err) {
      console.warn('[FolderIntake] IndexedDB get error:', err);
      return null;
    }
  }

  public static async processDirectoryHandle(
    dirHandle: FileSystemDirectoryHandleExtended,
    onProgress?: FolderScanProgressCallback,
  ): Promise<PhotoFileEntry[]> {
    if (typeof dirHandle.queryPermission === 'function') {
      let perm = await dirHandle.queryPermission({ mode: 'readwrite' });
      if (
        perm !== 'granted' &&
        typeof dirHandle.requestPermission === 'function'
      ) {
        perm = await dirHandle.requestPermission({ mode: 'readwrite' });
      }
      if (
        perm !== 'granted' &&
        typeof dirHandle.requestPermission === 'function'
      ) {
        perm = await dirHandle.requestPermission({ mode: 'read' });
      }
      if (perm !== 'granted') {
        throw new Error(`Permission denied to read folder "${dirHandle.name}"`);
      }
    }

    onProgress?.(0, dirHandle.name);
    const entries = await FolderIntake.scanDirectoryHandle(
      dirHandle,
      onProgress,
    );
    entries.sort(comparePhotoEntries);
    return entries;
  }

  // Tier 2: HTML5 File Input (webkitdirectory fallback)
  public static processFileList(fileList: FileList): PhotoFileEntry[] {
    const entries: PhotoFileEntry[] = [];
    for (let i = 0; i < fileList.length; i++) {
      const file = fileList[i];
      if (FolderIntake.isSupportedExtension(file.name)) {
        entries.push({
          name: file.name,
          relativePath: file.webkitRelativePath || file.name,
          file,
        });
      }
    }
    entries.sort(comparePhotoEntries);
    return entries;
  }

  // Direct bi-directional write-back of .xmp sidecars to disk (Tier 1)
  public static async writeSidecarToDisk(
    entry: PhotoFileEntry,
    xmlContent: string,
  ): Promise<boolean> {
    if (entry.dirHandle) {
      try {
        if (typeof entry.dirHandle.queryPermission === 'function') {
          const perm = await entry.dirHandle.queryPermission({
            mode: 'readwrite',
          });
          if (
            perm !== 'granted' &&
            typeof entry.dirHandle.requestPermission === 'function'
          ) {
            const req = await entry.dirHandle.requestPermission({
              mode: 'readwrite',
            });
            if (req !== 'granted') {
              console.warn(
                '[FolderIntake] Write permission for directory denied by user',
              );
              return false;
            }
          }
        }
        // Write stem-based XMP sidecar (e.g., _MG_2231.xmp)
        const stem =
          entry.name.substring(0, entry.name.lastIndexOf('.')) || entry.name;
        const sidecarName = `${stem}.xmp`;
        const fileHandle = await entry.dirHandle.getFileHandle(sidecarName, {
          create: true,
        });
        const writable = await fileHandle.createWritable();
        await writable.write(xmlContent);
        await writable.close();
        console.log(`[FolderIntake] Wrote sidecar to disk: ${sidecarName}`);
        return true;
      } catch (err) {
        console.error(
          `[FolderIntake] Failed to write sidecar for ${entry.name}:`,
          err,
        );
      }
    }
    return false;
  }

  // Read adjacent .xmp sidecar if exists (Tier 1)
  public static async readSidecarFromDisk(
    entry: PhotoFileEntry,
  ): Promise<string | null> {
    if (entry.dirHandle) {
      const stem =
        entry.name.substring(0, entry.name.lastIndexOf('.')) || entry.name;
      const candidates = [`${stem}.xmp`, `${entry.name}.xmp`];

      for (const sidecarName of candidates) {
        try {
          const fileHandle = await entry.dirHandle.getFileHandle(sidecarName);
          const file = await fileHandle.getFile();
          const text = await file.text();
          if (text) return text;
        } catch (_) {
          // Try next candidate
        }
      }
    }
    return null;
  }
}
