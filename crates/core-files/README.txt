core-files

Directory size scanning and safe file operations for the disk explorer.

- `scan_dir` walks one directory level and returns each immediate child with
  its recursive size, file and folder counts. Reparse points (junctions,
  symlinks) are skipped so cycles are never followed.
- The caller supplies progress and cancellation callbacks, so a long scan can
  stream progress to the UI and stop on request.
- `delete_to_recycle_bin` moves a file or folder to the Recycle Bin - never a
  permanent delete - using the Windows shell operation.
