use super::*;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ImportOptions {
    pub move_files: bool,
    pub consolidate_sidecars: bool,
    pub deduplicate_raw_over_jpeg: bool,
    pub skip_duplicates: bool,
    pub verify_checksum: bool,
    pub subfolder_name: Option<String>,
    pub convert_to_dng: bool,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            move_files: false,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: None,
            convert_to_dng: false,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ImportReport {
    pub total_found: u32,
    pub imported_count: u32,
    pub skipped_duplicates: u32,
    pub raw_over_jpeg_suppressed: u32,
    pub duplicate_clones_suppressed: u32,
    pub consolidated_sidecars: u32,
    pub error_count: u32,
    pub destination_catalog_path: String,
    pub error_messages: Vec<String>,
    pub dng_converted_count: u32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DngBatchReport {
    pub total_requested: u32,
    pub converted_count: u32,
    pub reconciled_existing_count: u32,
    pub skipped_count: u32,
    pub failed_count: u32,
    pub total_source_bytes: u64,
    pub total_dng_bytes: u64,
    pub space_reclaimed_bytes: u64,
    pub reports: Vec<crate::dng::DngConvertReport>,
    pub error_messages: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ExportPackageStats {
    pub total_requested: u32,
    pub exported_count: u32,
    pub error_count: u32,
    pub destination_catalog_path: String,
    pub error_messages: Vec<String>,
}


impl Database {
    /// Batch converts selected catalog photos into Archival DNG containers.
    /// Filters out already-DNG and non-RAW files automatically.
    /// Updates the SQLite catalog records in-place, preserving star ratings, flags, and XMP edits.
    pub fn batch_convert_catalog_to_dng<P: AsRef<Path>>(
        catalog_folder: P,
        photo_paths: &[String],
        delete_original: bool,
        progress: Option<&(dyn Fn(u32, u32, &str) + Sync)>,
    ) -> std::result::Result<DngBatchReport, String> {
        let catalog_path = Self::resolve_catalog_path(catalog_folder.as_ref(), false);
        let db = Self::open(&catalog_path).map_err(|e| e.to_string())?;

        let mut candidates: Vec<PathBuf> = Vec::new();
        let mut skipped_count = 0u32;
        for path_str in photo_paths {
            let p = Path::new(path_str);
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if ext == "dng" || !is_raw_format(p) {
                skipped_count += 1;
            } else {
                candidates.push(p.to_path_buf());
            }
        }

        let total_candidates = candidates.len() as u32;
        let mut converted_count = 0u32;
        let mut reconciled_existing_count = 0u32;
        let mut failed_count = 0u32;
        let mut total_source_bytes = 0u64;
        let mut total_dng_bytes = 0u64;
        let mut space_reclaimed_bytes = 0u64;
        let mut reports: Vec<crate::dng::DngConvertReport> = Vec::new();
        let mut error_messages: Vec<String> = Vec::new();

        for (idx, src_path) in candidates.iter().enumerate() {
            let file_name = src_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if let Some(cb) = progress {
                cb(idx as u32, total_candidates, &file_name);
            }

            if !src_path.exists() {
                failed_count += 1;
                error_messages.push(format!("Source RAW file not found: {}", src_path.display()));
                continue;
            }

            let dng_opts = crate::dng::DngConvertOptions {
                output_path: None, // allows smart collision verification & disambiguation
                delete_original,
                verify: true,
                quiet: true,
            };

            match crate::dng::convert_raw_to_dng(src_path, &dng_opts) {
                Ok(rep) => {
                    let src_str = src_path.to_string_lossy().to_string();
                    let dng_str = rep.dng_path.to_string_lossy().to_string();
                    if delete_original {
                        if let Err(e) = db.update_photo_path(&src_str, &dng_str, rep.dng_size_bytes as i64) {
                            error_messages.push(format!("Failed to update database for {}: {}", dng_str, e));
                        }
                    } else {
                        if let Err(e) = db.insert_dng_photo_from_source(&src_str, &dng_str, rep.dng_size_bytes as i64) {
                            error_messages.push(format!("Failed to insert DNG record in database for {}: {}", dng_str, e));
                        }
                    }
                    if rep.already_existed {
                        reconciled_existing_count += 1;
                    }
                    if rep.deleted_original {
                        if rep.already_existed {
                            // Entire duplicate original RAW was deleted with zero new bytes written to disk
                            space_reclaimed_bytes += rep.source_size_bytes;
                        } else if rep.source_size_bytes > rep.dng_size_bytes {
                            // A newly transcoded DNG was written to disk; net space reclaimed is the size difference
                            space_reclaimed_bytes += rep.source_size_bytes - rep.dng_size_bytes;
                        }
                    }
                    converted_count += 1;
                    total_source_bytes += rep.source_size_bytes;
                    total_dng_bytes += rep.dng_size_bytes;
                    reports.push(rep);
                }
                Err(e) => {
                    failed_count += 1;
                    error_messages.push(format!("Failed to convert {}: {}", src_path.display(), e));
                }
            }
        }

        if let Some(cb) = progress {
            cb(total_candidates, total_candidates, "Batch conversion complete");
        }

        Ok(DngBatchReport {
            total_requested: photo_paths.len() as u32,
            converted_count,
            reconciled_existing_count,
            skipped_count,
            failed_count,
            total_source_bytes,
            total_dng_bytes,
            space_reclaimed_bytes,
            reports,
            error_messages,
        })
    }

    /// Exports a selection of photos to an isolated portable project package.
    /// Copies/moves RAW images, XMP sidecars, and Takeout JSON files, and builds a dedicated .firstproof/catalog.db.
    pub fn export_portable_package<P: AsRef<Path>>(
        &self,
        source_photo_paths: &[String],
        destination_folder: P,
        move_files: bool,
    ) -> std::result::Result<ExportPackageStats, String> {
        let dest_folder = destination_folder.as_ref();
        fs::create_dir_all(dest_folder).map_err(|e| e.to_string())?;

        let dest_catalog_path = Self::resolve_catalog_path(dest_folder, true);
        let dest_db = Self::open(&dest_catalog_path).map_err(|e| e.to_string())?;

        let mut exported_count = 0u32;
        let mut error_count = 0u32;
        let mut error_messages = Vec::new();

        for src_path_str in source_photo_paths {
            let src_path = Path::new(src_path_str);
            if !src_path.exists() {
                error_count += 1;
                error_messages.push(format!("Source file not found: {}", src_path_str));
                continue;
            }

            let file_name = match src_path.file_name() {
                Some(n) => n,
                None => {
                    error_count += 1;
                    error_messages.push(format!("Invalid file name for: {}", src_path_str));
                    continue;
                }
            };

            let dest_file_path = dest_folder.join(file_name);

            // 1. Transfer master image file
            if let Err(e) = transfer_file(src_path, &dest_file_path, move_files) {
                error_count += 1;
                error_messages.push(format!("Failed to transfer {}: {}", src_path_str, e));
                continue;
            }

            // 2. Transfer accompanying sidecars (XMP and Takeout)
            let sidecar_candidates = [
                // standard stem.xmp
                (src_path.with_extension("xmp"), dest_folder.join(format!("{}.xmp", src_path.file_stem().unwrap_or_default().to_string_lossy()))),
                // Lightroom filename.ext.xmp
                (PathBuf::from(format!("{}.xmp", src_path_str)), dest_folder.join(format!("{}.xmp", file_name.to_string_lossy()))),
            ];

            for (src_sidecar, dst_sidecar) in sidecar_candidates {
                if src_sidecar.exists() && src_sidecar != src_path {
                    let _ = transfer_file(&src_sidecar, &dst_sidecar, move_files);
                }
            }

            // Google Takeout sidecar
            if let Some(src_json) = crate::takeout::match_takeout_json(src_path) {
                if let Some(json_name) = src_json.file_name() {
                    let dst_json = dest_folder.join(json_name);
                    let _ = transfer_file(&src_json, &dst_json, move_files);
                }
            }

            // 3. Populate metadata in destination catalog
            if let Ok(Some(mut record)) = self.get_photo(src_path_str) {
                record.file_path = dest_file_path.to_string_lossy().to_string();
                record.file_name = file_name.to_string_lossy().to_string();
                record.updated_at = current_timestamp();
                let _ = dest_db.upsert_photo(&record);
            } else {
                // If not in current DB, index the new file directly
                let _ = dest_db.index_folder(dest_folder);
            }

            // 4. Remove from source DB if move_files requested
            if move_files {
                let _ = self.delete_photo(src_path_str);
            }

            exported_count += 1;
        }

        Ok(ExportPackageStats {
            total_requested: source_photo_paths.len() as u32,
            exported_count,
            error_count,
            destination_catalog_path: dest_catalog_path.to_string_lossy().to_string(),
            error_messages,
        })
    }

    /// Imports photos from source paths (or folders) into a target library folder.
    /// Implements deterministic deduplication (RAW over JPEG, active edits win, DNG preference),
    /// sidecar consolidation into a single First Proof XMP, and bit-level checksum verification before deletion.
    pub fn import_to_library<P: AsRef<Path>>(
        &self,
        source_paths_or_folders: &[String],
        destination_folder: P,
        options: &ImportOptions,
        progress: Option<&(dyn Fn(u32, u32, &str) + Sync)>,
    ) -> std::result::Result<ImportReport, String> {
        let base_dest = destination_folder.as_ref();
        let dest_folder = if let Some(sub) = &options.subfolder_name {
            let trimmed = sub.trim();
            if !trimmed.is_empty() {
                base_dest.join(trimmed)
            } else {
                base_dest.to_path_buf()
            }
        } else {
            base_dest.to_path_buf()
        };
        fs::create_dir_all(&dest_folder).map_err(|e| e.to_string())?;

        let dest_catalog_path = Self::resolve_catalog_path(base_dest, false);
        let dest_db = Self::open(&dest_catalog_path).map_err(|e| e.to_string())?;

        // Preload destination library photos for library-wide duplicate detection
        let dest_existing_photos = dest_db.get_all_photos().unwrap_or_default();
        use std::collections::{HashMap, HashSet};
        let mut dest_by_name_and_size: HashSet<(String, i64)> = HashSet::new();
        let mut dest_by_stem: HashMap<String, Vec<PhotoRecord>> = HashMap::new();
        for r in dest_existing_photos {
            dest_by_name_and_size.insert((r.file_name.to_lowercase(), r.file_size));
            let stem = Path::new(&r.file_path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let norm = normalize_stem(&stem);
            dest_by_stem.entry(norm).or_default().push(r);
        }

        // 1. Gather all candidate images
        let mut candidates: Vec<PathBuf> = Vec::new();
        for src_str in source_paths_or_folders {
            let p = Path::new(src_str);
            if p.is_dir() {
                for entry in WalkDir::new(p)
                    .follow_links(false)
                    .into_iter()
                    .filter_map(|e| e.ok())
                {
                    let path = entry.path();
                    if path.is_file() && is_supported_image(path) {
                        candidates.push(path.to_path_buf());
                    }
                }
            } else if p.is_file() && is_supported_image(p) {
                candidates.push(p.to_path_buf());
            }
        }

        let total_found = candidates.len() as u32;
        if let Some(cb) = progress {
            cb(0, total_found, &format!("Found {} files. Resolving masters...", total_found));
        }
        let mut imported_count = 0u32;
        let mut skipped_duplicates = 0u32;
        let mut raw_over_jpeg_suppressed = 0u32;
        let mut duplicate_clones_suppressed = 0u32;
        let mut consolidated_sidecars = 0u32;
        let mut dng_converted_count = 0u32;
        let mut error_count = 0u32;
        let mut error_messages = Vec::new();

        // 2. Group candidates by normalized stem and cluster into distinct captures
        use std::collections::BTreeMap;
        let mut stem_groups: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for c in candidates {
            let stem = c.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let norm = normalize_stem(&stem);
            stem_groups.entry(norm).or_default().push(c);
        }

        let mut capture_groups: Vec<Vec<PathBuf>> = Vec::new();
        for (_stem, group) in stem_groups {
            let mut partitioned: Vec<Vec<PathBuf>> = Vec::new();
            for item in group {
                let mut matched = false;
                for cluster in &mut partitioned {
                    if cluster.iter().any(|existing| are_same_capture(existing, &item)) {
                        cluster.push(item.clone());
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    partitioned.push(vec![item]);
                }
            }
            capture_groups.extend(partitioned);
        }

        // 3. Deduplicate within capture groups according to precedence hierarchy
        let mut winning_candidates: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
        for group in capture_groups {
            if group.len() == 1 {
                winning_candidates.push((group[0].clone(), Vec::new()));
                continue;
            }

            if options.deduplicate_raw_over_jpeg {
                let mut sorted_group = group.clone();
                sorted_group.sort_by_key(|p| score_candidate(p));
                let winner = sorted_group[0].clone();
                let siblings: Vec<PathBuf> = sorted_group.into_iter().skip(1).collect();

                for sib in &siblings {
                    if !is_raw_format(sib) && is_raw_format(&winner) {
                        raw_over_jpeg_suppressed += 1;
                    } else {
                        duplicate_clones_suppressed += 1;
                    }
                }
                winning_candidates.push((winner, siblings));
            } else {
                // All Copies: preserve every file in the capture cluster as an individual import candidate
                for item in group {
                    winning_candidates.push((item, Vec::new()));
                }
            }
        }

        // 4. Plan each winning candidate sequentially (duplicate suppression & collision-free target paths)
        struct PlannedImportItem {
            src_path: PathBuf,
            siblings: Vec<PathBuf>,
            src_size: i64,
            is_convertible_raw: bool,
            target_dest_path: PathBuf,
            existing_record: Option<PhotoRecord>,
        }

        let mut reserved_dest_paths: HashSet<PathBuf> = HashSet::new();
        let mut planned_items: Vec<PlannedImportItem> = Vec::with_capacity(winning_candidates.len());

        for (src_path, siblings) in winning_candidates {
            let file_name_str = src_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let file_name = match src_path.file_name() {
                Some(n) => n,
                None => {
                    error_count += 1;
                    error_messages.push(format!("Invalid file name: {}", src_path.display()));
                    continue;
                }
            };

            let src_path_str = src_path.to_string_lossy().to_string();
            let src_file_name_lower = file_name_str.to_lowercase();
            let src_stem = src_path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let src_stem_norm = normalize_stem(&src_stem);
            let src_size = fs::metadata(&src_path).map(|m| m.len() as i64).unwrap_or(0);
            let dest_file_path = dest_folder.join(file_name);

            // Check duplicate suppression across entire destination library
            if options.skip_duplicates {
                let mut is_dup = false;
                // 1. Direct match in destination folder
                if dest_file_path.exists() {
                    if let Ok(dst_meta) = fs::metadata(&dest_file_path) {
                        let dst_size = dst_meta.len() as i64;
                        if destination_outranks_source(&dest_file_path, dst_size, &src_path, src_size, &src_stem_norm) {
                            is_dup = true;
                        }
                    }
                }

                // 2. Exact filename + size match anywhere in destination library
                if !is_dup && dest_by_name_and_size.contains(&(src_file_name_lower.clone(), src_size)) && src_size > 0 {
                    is_dup = true;
                }

                // 3. Capture match in destination library across all folders
                if !is_dup {
                    if let Some(existing_records) = dest_by_stem.get(&src_stem_norm) {
                        let src_record = self.get_photo(&src_path_str).ok().flatten();
                        is_dup = existing_records.iter().any(|dest_r| {
                            let dest_p = Path::new(&dest_r.file_path);
                            let is_same_capture = if dest_r.file_size == src_size && src_size > 0 {
                                true
                            } else if let (Some(t_dest), Some(t_src)) = (dest_r.taken_time, src_record.as_ref().and_then(|r| r.taken_time)) {
                                (t_dest - t_src).abs() <= 5
                            } else {
                                are_same_capture(dest_p, &src_path)
                            };

                            if is_same_capture {
                                destination_outranks_source(dest_p, dest_r.file_size, &src_path, src_size, &src_stem_norm)
                            } else {
                                false
                            }
                        });
                    }
                }

                if is_dup {
                    skipped_duplicates += 1;
                    continue;
                }
            }

            let is_convertible_raw = options.convert_to_dng
                && is_raw_format(&src_path)
                && src_path.extension().and_then(|e| e.to_str()).map(|s| s.to_lowercase()) != Some("dng".to_string());

            let candidate_name = if is_convertible_raw {
                format!("{}.dng", src_stem)
            } else {
                file_name_str.clone()
            };
            let mut target_dest_path = dest_folder.join(&candidate_name);
            if target_dest_path.exists() || reserved_dest_paths.contains(&target_dest_path) {
                let mut resolved = resolve_unique_destination_path(&dest_folder, std::ffi::OsStr::new(&candidate_name));
                while reserved_dest_paths.contains(&resolved) {
                    let stem = Path::new(&candidate_name).file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
                    let ext = Path::new(&candidate_name).extension().and_then(|e| e.to_str()).unwrap_or("");
                    let mut counter = 1u32;
                    loop {
                        let next_name = if ext.is_empty() {
                            format!("{}_{}", stem, counter)
                        } else {
                            format!("{}_{}.{}", stem, counter, ext)
                        };
                        let next_path = dest_folder.join(next_name);
                        if !next_path.exists() && !reserved_dest_paths.contains(&next_path) {
                            resolved = next_path;
                            break;
                        }
                        counter += 1;
                    }
                }
                target_dest_path = resolved;
            }
            reserved_dest_paths.insert(target_dest_path.clone());

            let existing_record = self.get_photo(&src_path_str).ok().flatten();

            planned_items.push(PlannedImportItem {
                src_path,
                siblings,
                src_size,
                is_convertible_raw,
                target_dest_path,
                existing_record,
            });
        }

        // 5. Execute I/O + DNG transcoding in parallel across workers
        use rayon::prelude::*;
        use std::sync::atomic::{AtomicU32, Ordering};

        struct ImportWorkerOutcome {
            src_path_str: String,
            record: Option<PhotoRecord>,
            dng_converted: bool,
            consolidated_sidecar: bool,
            errors: Vec<String>,
            failed: bool,
        }

        let total_planned = planned_items.len() as u32;
        let progress_counter = AtomicU32::new(0);

        let outcomes: Vec<ImportWorkerOutcome> = planned_items
            .into_par_iter()
            .map(|item| {
                let src_path = item.src_path;
                let siblings = item.siblings;
                let src_path_str = src_path.to_string_lossy().to_string();
                let file_name_str = src_path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();

                let curr = progress_counter.fetch_add(1, Ordering::Relaxed) + 1;
                if let Some(cb) = progress {
                    cb(curr, total_planned, &file_name_str);
                }

                let mut worker_errors = Vec::new();
                let mut consolidated_sidecar = false;
                let mut dng_converted = false;

                // Read source sidecars before transferring master negative (in case convert_to_dng removes src_path)
                let pre_matched_takeout_json = takeout::match_takeout_json(&src_path);
                let pre_read_consolidated_xmp = if options.consolidate_sidecars {
                    let mut xmp_data = xmp::io::read_xmp_file(&src_path).ok();
                    if xmp_data.is_none() {
                        for sib in &siblings {
                            if let Ok(data) = xmp::io::read_xmp_file(sib) {
                                xmp_data = Some(data);
                                break;
                            }
                        }
                    }
                    if let Some(ref json_path) = pre_matched_takeout_json {
                        if let Ok(takeout_meta) = takeout::parse_takeout_json(json_path) {
                            let mut data = xmp_data.unwrap_or_default();
                            if data.title.is_none() && !takeout_meta.title.is_empty() {
                                data.title = Some(takeout_meta.title);
                            }
                            if data.description.is_none() && takeout_meta.description.is_some() {
                                data.description = takeout_meta.description;
                            }
                            if data.latitude.is_none() && takeout_meta.latitude.is_some() {
                                data.latitude = takeout_meta.latitude;
                            }
                            if data.longitude.is_none() && takeout_meta.longitude.is_some() {
                                data.longitude = takeout_meta.longitude;
                            }
                            xmp_data = Some(data);
                        }
                    }
                    xmp_data
                } else {
                    None
                };

                // Transfer master negative FIRST before writing destination sidecars or deleting source sidecars/siblings
                let (actual_dest_path, actual_dest_size, pre_extracted_meta) = if item.is_convertible_raw {
                    let dng_opts = crate::dng::DngConvertOptions {
                        output_path: Some(item.target_dest_path.clone()),
                        delete_original: options.move_files,
                        verify: true,
                        quiet: true,
                    };

                    match crate::dng::convert_raw_to_dng_with_metadata(&src_path, &dng_opts) {
                        Ok((rep, meta)) => {
                            dng_converted = true;
                            (rep.dng_path, rep.dng_size_bytes as i64, meta)
                        }
                        Err(e) => {
                            worker_errors.push(format!("Failed to convert {} to Archival DNG: {}", src_path.display(), e));
                            return ImportWorkerOutcome {
                                src_path_str,
                                record: None,
                                dng_converted: false,
                                consolidated_sidecar: false,
                                errors: worker_errors,
                                failed: true,
                            };
                        }
                    }
                } else {
                    if options.move_files {
                        if let Err(e) = fs::copy(&src_path, &item.target_dest_path) {
                            worker_errors.push(format!("Failed to copy {}: {}", src_path.display(), e));
                            return ImportWorkerOutcome {
                                src_path_str,
                                record: None,
                                dng_converted: false,
                                consolidated_sidecar: false,
                                errors: worker_errors,
                                failed: true,
                            };
                        }

                        // Bit-level cryptographic verification before source deletion
                        match crate::checksum::verify_files_identical(&src_path, &item.target_dest_path) {
                            Ok(true) => {
                                if let Err(e) = fs::remove_file(&src_path) {
                                    worker_errors.push(format!("Failed to remove source negative {}: {}", src_path.display(), e));
                                }
                            }
                            Ok(false) => {
                                worker_errors.push(format!("Cryptographic checksum verification failed for {}: source negative preserved", src_path.display()));
                                return ImportWorkerOutcome {
                                    src_path_str,
                                    record: None,
                                    dng_converted: false,
                                    consolidated_sidecar: false,
                                    errors: worker_errors,
                                    failed: true,
                                };
                            }
                            Err(e) => {
                                worker_errors.push(format!("Verification I/O error for {}: {}. Source negative preserved", src_path.display(), e));
                                return ImportWorkerOutcome {
                                    src_path_str,
                                    record: None,
                                    dng_converted: false,
                                    consolidated_sidecar: false,
                                    errors: worker_errors,
                                    failed: true,
                                };
                            }
                        }
                    } else if let Err(e) = fs::copy(&src_path, &item.target_dest_path) {
                        worker_errors.push(format!("Failed to copy {}: {}", src_path.display(), e));
                        return ImportWorkerOutcome {
                            src_path_str,
                            record: None,
                            dng_converted: false,
                            consolidated_sidecar: false,
                            errors: worker_errors,
                            failed: true,
                        };
                    }
                    (item.target_dest_path, item.src_size, None)
                };

                // Consolidate or transfer sidecars AFTER master file transfer succeeded
                if options.consolidate_sidecars {
                    if let Some(data) = pre_read_consolidated_xmp {
                        let dst_xmp = actual_dest_path.with_extension("xmp");
                        let xml_str = xmp::generate_xmp(&data);
                        if let Err(e) = fs::write(&dst_xmp, xml_str) {
                            worker_errors.push(format!("Failed to write consolidated XMP for {}: {}", src_path.display(), e));
                        } else {
                            consolidated_sidecar = true;
                        }
                    }

                    // If moving, clean up disparate source sidecars and suppressed siblings now that master transfer succeeded
                    if options.move_files {
                        let sidecars = [
                            src_path.with_extension("xmp"),
                            PathBuf::from(format!("{}.xmp", src_path_str)),
                        ];
                        for s in &sidecars {
                            if s.exists() && s != &src_path {
                                let _ = fs::remove_file(s);
                            }
                        }
                        if let Some(ref json_path) = pre_matched_takeout_json {
                            let _ = fs::remove_file(json_path);
                        }
                        for sib in &siblings {
                            let _ = fs::remove_file(sib);
                            let sib_str = sib.to_string_lossy().to_string();
                            let sib_sidecars = [
                                sib.with_extension("xmp"),
                                PathBuf::from(format!("{}.xmp", sib_str)),
                            ];
                            for s in &sib_sidecars {
                                if s.exists() && s != sib {
                                    let _ = fs::remove_file(s);
                                }
                            }
                            if let Some(json_path) = takeout::match_takeout_json(sib) {
                                let _ = fs::remove_file(json_path);
                            }
                        }
                    }
                } else {
                    let dst_xmp = actual_dest_path.with_extension("xmp");
                    let dst_full_xmp = PathBuf::from(format!("{}.xmp", actual_dest_path.to_string_lossy()));
                    let sidecar_candidates = [
                        (src_path.with_extension("xmp"), dst_xmp),
                        (PathBuf::from(format!("{}.xmp", src_path_str)), dst_full_xmp),
                    ];
                    for (src_s, dst_s) in sidecar_candidates {
                        if src_s.exists() && src_s != src_path {
                            let _ = fs::copy(&src_s, &dst_s);
                            if options.move_files {
                                let _ = fs::remove_file(&src_s);
                            }
                        }
                    }
                    if let Some(src_json) = pre_matched_takeout_json {
                        if let Some(jname) = src_json.file_name() {
                            let dst_json = dest_folder.join(jname);
                            let _ = fs::copy(&src_json, &dst_json);
                            if options.move_files {
                                let _ = fs::remove_file(&src_json);
                            }
                        }
                    }
                }

                let record = if let Some(mut rec) = item.existing_record {
                    rec.file_path = actual_dest_path.to_string_lossy().to_string();
                    rec.file_name = actual_dest_path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or(file_name_str);
                    rec.file_size = actual_dest_size;
                    rec.updated_at = current_timestamp();
                    rec
                } else {
                    let raw_meta = pre_extracted_meta.or_else(|| raw::extract_metadata(&actual_dest_path).ok());
                    let now = current_timestamp();
                    PhotoRecord {
                        id: 0,
                        file_path: actual_dest_path.to_string_lossy().to_string(),
                        file_name: actual_dest_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                        file_size: actual_dest_size,
                        modified_time: now,
                        camera_make: raw_meta.as_ref().and_then(|m| m.camera_make.clone()),
                        camera_model: raw_meta.as_ref().and_then(|m| m.camera_model.clone()),
                        lens_model: raw_meta.as_ref().and_then(|m| m.lens_model.clone()),
                        iso: raw_meta.as_ref().and_then(|m| m.iso),
                        aperture: raw_meta.as_ref().and_then(|m| m.aperture),
                        shutter_speed: raw_meta.as_ref().and_then(|m| m.shutter_speed.clone()),
                        focal_length: raw_meta.as_ref().and_then(|m| m.focal_length),
                        taken_time: raw_meta.as_ref().and_then(|m| m.taken_time),
                        latitude: raw_meta.as_ref().and_then(|m| m.latitude),
                        longitude: raw_meta.as_ref().and_then(|m| m.longitude),
                        title: None,
                        description: raw_meta.as_ref().and_then(|m| m.description.clone()),
                        creator: raw_meta.as_ref().and_then(|m| m.creator.clone()),
                        copyright: raw_meta.as_ref().and_then(|m| m.copyright.clone()),
                        keywords: None,
                        rating: None,
                        status: "None".to_string(),
                        has_xmp: actual_dest_path.with_extension("xmp").exists(),
                        has_takeout: false,
                        created_at: now,
                        updated_at: now,
                    }
                };

                ImportWorkerOutcome {
                    src_path_str,
                    record: Some(record),
                    dng_converted,
                    consolidated_sidecar,
                    errors: worker_errors,
                    failed: false,
                }
            })
            .collect();

        let mut records_to_insert: Vec<PhotoRecord> = Vec::with_capacity(outcomes.len());
        for outcome in outcomes {
            error_messages.extend(outcome.errors);
            if outcome.failed {
                error_count += 1;
                continue;
            }
            if outcome.dng_converted {
                dng_converted_count += 1;
            }
            if outcome.consolidated_sidecar {
                consolidated_sidecars += 1;
            }
            if let Some(rec) = outcome.record {
                records_to_insert.push(rec);
            }
            if options.move_files {
                if let Ok(conn) = self.conn.lock() {
                    let _ = conn.execute("DELETE FROM photos WHERE file_path = ?1", [&outcome.src_path_str]);
                }
            }
            imported_count += 1;
        }

        // Atomic SQL transaction insert into destination catalog database
        if !records_to_insert.is_empty() {
            let mut conn = dest_db.conn.lock().unwrap_or_else(|e| e.into_inner());
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            for record in &records_to_insert {
                let mut stmt = tx.prepare_cached(
                    "INSERT INTO photos (
                        file_path, file_name, file_size, modified_time,
                        camera_make, camera_model, lens_model, iso, aperture, shutter_speed, focal_length,
                        taken_time, latitude, longitude, title, description, creator, copyright, keywords, rating, status,
                        has_xmp, has_takeout, created_at, updated_at
                    ) VALUES (
                        ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25
                    ) ON CONFLICT(file_path) DO UPDATE SET
                        file_name = excluded.file_name,
                        file_size = excluded.file_size,
                        modified_time = excluded.modified_time,
                        camera_make = excluded.camera_make,
                        camera_model = excluded.camera_model,
                        lens_model = excluded.lens_model,
                        iso = excluded.iso,
                        aperture = excluded.aperture,
                        shutter_speed = excluded.shutter_speed,
                        focal_length = excluded.focal_length,
                        taken_time = excluded.taken_time,
                        latitude = excluded.latitude,
                        longitude = excluded.longitude,
                        title = excluded.title,
                        description = excluded.description,
                        creator = excluded.creator,
                        copyright = excluded.copyright,
                        keywords = excluded.keywords,
                        rating = excluded.rating,
                        status = excluded.status,
                        has_xmp = excluded.has_xmp,
                        has_takeout = excluded.has_takeout,
                        updated_at = excluded.updated_at"
                ).map_err(|e| e.to_string())?;

                stmt.execute(rusqlite::params![
                    record.file_path, record.file_name, record.file_size, record.modified_time,
                    record.camera_make, record.camera_model, record.lens_model, record.iso,
                    record.aperture, record.shutter_speed, record.focal_length, record.taken_time,
                    record.latitude, record.longitude, record.title, record.description,
                    record.creator, record.copyright, record.keywords, record.rating, record.status,
                    record.has_xmp as i32, record.has_takeout as i32, record.created_at, record.updated_at
                ]).map_err(|e| e.to_string())?;
            }
            tx.commit().map_err(|e| e.to_string())?;
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
        } else if imported_count > 0 {
            let _ = dest_db.index_folder(&dest_folder);
        }

        Ok(ImportReport {
            total_found,
            imported_count,
            skipped_duplicates,
            raw_over_jpeg_suppressed,
            duplicate_clones_suppressed,
            consolidated_sidecars,
            error_count,
            destination_catalog_path: dest_catalog_path.to_string_lossy().to_string(),
            error_messages,
            dng_converted_count,
        })
    }
}


fn resolve_unique_destination_path(dest_folder: &Path, file_name: &std::ffi::OsStr) -> PathBuf {
    let mut target = dest_folder.join(file_name);
    if !target.exists() {
        return target;
    }
    let p = Path::new(file_name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
    let mut counter = 1;
    loop {
        let new_name = if ext.is_empty() {
            format!("{}_{}", stem, counter)
        } else {
            format!("{}_{}.{}", stem, counter, ext)
        };
        target = dest_folder.join(new_name);
        if !target.exists() {
            return target;
        }
        counter += 1;
    }
}

/// Returns true if the destination photo already in the library has equal or higher precedence than the source photo.
/// If the library only has a derivative and the source photo is a true original negative, returns false (allowing original to be imported).
fn destination_outranks_source(
    dest_path: &Path,
    _dest_size: i64,
    src_path: &Path,
    _src_size: i64,
    normalized_stem: &str,
) -> bool {
    let dest_ext = dest_path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let src_ext = src_path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();

    let dest_is_raw = is_raw_format(dest_path);
    let src_is_raw = is_raw_format(src_path);

    // Format tiers: 0 = Camera RAW, 1 = Archival DNG, 2 = Raster/JPEG
    let dest_format_tier = if dest_is_raw { if dest_ext == "dng" { 1 } else { 0 } } else { 2 };
    let src_format_tier = if src_is_raw { if src_ext == "dng" { 1 } else { 0 } } else { 2 };

    // 1. Format Tier Precedence:
    // If Source is a higher format tier (e.g. Camera RAW vs JPEG derivative, or Camera RAW vs DNG),
    // Destination NEVER outranks Source: the original RAW negative must be imported!
    if src_format_tier < dest_format_tier {
        return false;
    }
    // If Destination is already a higher format tier (e.g. RAW master in library, source is JPEG derivative),
    // Destination outranks Source: skip the lower-tier derivative clone.
    if dest_format_tier < src_format_tier {
        return true;
    }

    // 2. Stem Cleanliness Precedence (within the same format tier):
    // A clean un-suffixed stem (e.g. "IMG_1234") represents the original camera file,
    // while suffixed stems (e.g. "IMG_1234_edited", "IMG_1234-1") represent derivative exports.
    let dest_stem = dest_path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let src_stem = src_path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let dest_is_clean = dest_stem == normalized_stem;
    let src_is_clean = src_stem == normalized_stem;

    if !dest_is_clean && src_is_clean {
        // Destination only has an edited/derivative clone, source is the clean original -> import it!
        return false;
    }
    if dest_is_clean && !src_is_clean {
        // Destination already has the clean original, source is an edited clone -> skip source!
        return true;
    }

    // 3. Same format tier and same stem cleanliness:
    // Destination already has an equivalent master/derivative. Destination outranks source.
    true
}


fn transfer_file<P: AsRef<Path>, Q: AsRef<Path>>(src: P, dst: Q, move_file: bool) -> std::io::Result<()> {
    let src = src.as_ref();
    let dst = dst.as_ref();
    if move_file {
        if fs::rename(src, dst).is_err() {
            // Cross-device move fallback
            fs::copy(src, dst)?;
            fs::remove_file(src)?;
        }
    } else {
        fs::copy(src, dst)?;
    }
    Ok(())
}

