import { ClipboardCopy, ExternalLink, FolderOpen, FolderSearch, Info, MoreHorizontal, PenLine, SquareTerminal, Trash2, Type } from 'lucide-react';
import { useCallback, useRef, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { formatBytes } from '../../lib/format';
import { notify } from '../../stores/notificationStore';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { ContextMenu } from '../ui/ContextMenu';
import { Dialog } from '../ui/Dialog';
import type { MenuEntry, MenuPosition } from '../ui/menu';

export interface FileTarget {
  path: string;
  name: string;
  isDir: boolean;
  sizeBytes?: number;
}

function parentOf(path: string): string {
  const trimmed = path.replace(/[\\/]+$/, '');
  const index = trimmed.lastIndexOf('\\');
  return index > 2 ? trimmed.slice(0, index) : trimmed.slice(0, index + 1);
}

async function copy(text: string, what: string) {
  try {
    await navigator.clipboard.writeText(text);
    notify('low', `${what} copied`, text);
  } catch {
    notify('high', 'Could not copy', 'The clipboard is not available right now.');
  }
}

/**
 * Windows 11-style right-click menu for files and folders, shared by every
 * file list. Returns `open(target, position)` and the element to render
 * (menu + rename and delete dialogs). Deletion always confirms and goes to
 * the Recycle Bin; "Show more options" opens the real Explorer menu.
 */
export function useFileMenu({ onScanFolder, onChanged }: { onScanFolder?: (path: string) => void; onChanged?: () => void } = {}) {
  const [target, setTarget] = useState<FileTarget | null>(null);
  const [position, setPosition] = useState<MenuPosition | null>(null);
  const [renaming, setRenaming] = useState<FileTarget | null>(null);
  const [deleting, setDeleting] = useState<FileTarget | null>(null);
  const [busy, setBusy] = useState(false);
  const [newName, setNewName] = useState('');
  const [renameError, setRenameError] = useState<string | null>(null);
  const nameRef = useRef<HTMLInputElement>(null);

  const open = useCallback((next: FileTarget, at: MenuPosition) => {
    setTarget(next);
    setPosition(at);
  }, []);
  const close = useCallback(() => setPosition(null), []);

  const run = (command: string, args: Record<string, unknown>, failure: string) => {
    invoke(command, args).catch((err) => notify('high', failure, String(err)));
  };

  const entries: MenuEntry[] = target
    ? [
        { id: 'open', label: 'Open', icon: ExternalLink, shortcut: 'Enter', onSelect: () => run('file_open', { path: target.path }, 'Could not open') },
        {
          id: 'reveal',
          label: target.isDir ? 'Open in File Explorer' : 'Show in File Explorer',
          icon: FolderOpen,
          onSelect: () => run('reveal_path', { path: target.path }, 'Could not open File Explorer'),
        },
        {
          id: 'terminal',
          label: 'Open in Terminal',
          icon: SquareTerminal,
          onSelect: () => run('open_terminal_here', { path: target.isDir ? target.path : parentOf(target.path) }, 'Could not open a terminal'),
        },
        ...(target.isDir && onScanFolder
          ? [{ id: 'scan', label: 'Analyze this folder', icon: FolderSearch, onSelect: () => onScanFolder(target.path) } as MenuEntry]
          : []),
        { kind: 'separator', id: 'sep1' },
        { id: 'copy-path', label: 'Copy as path', icon: ClipboardCopy, shortcut: 'Ctrl+Shift+C', onSelect: () => void copy(target.path, 'Path') },
        { id: 'copy-name', label: 'Copy name', icon: Type, onSelect: () => void copy(target.name, 'Name') },
        {
          id: 'rename',
          label: 'Rename',
          icon: PenLine,
          shortcut: 'F2',
          disabled: /^[a-z]:\\?$/i.test(target.path),
          onSelect: () => {
            setRenaming(target);
            setNewName(target.name);
            setRenameError(null);
          },
        },
        { id: 'properties', label: 'Properties', icon: Info, shortcut: 'Alt+Enter', onSelect: () => run('file_properties', { path: target.path }, 'Could not open Properties') },
        { kind: 'separator', id: 'sep2' },
        {
          id: 'delete',
          label: 'Move to Recycle Bin',
          icon: Trash2,
          shortcut: 'Del',
          danger: true,
          disabled: /^[a-z]:\\?$/i.test(target.path),
          onSelect: () => setDeleting(target),
        },
        { kind: 'separator', id: 'sep3' },
        {
          id: 'more',
          label: 'Show more options',
          icon: MoreHorizontal,
          shortcut: 'Shift+F10',
          onSelect: () => {
            const at = position ?? { x: 0, y: 0 };
            run('shell_context_menu', { path: target.path, x: at.x, y: at.y }, 'Could not open the Windows menu');
          },
        },
      ]
    : [];

  const submitRename = async () => {
    if (!renaming) return;
    setBusy(true);
    setRenameError(null);
    try {
      await invoke<string>('file_rename', { path: renaming.path, newName });
      notify('low', 'Renamed', `${renaming.name} → ${newName.trim()}`);
      setRenaming(null);
      onChanged?.();
    } catch (err) {
      setRenameError(String(err).replace(/^.*?: /, ''));
    } finally {
      setBusy(false);
    }
  };

  const confirmDelete = async () => {
    if (!deleting) return;
    setBusy(true);
    try {
      await invoke('delete_to_bin', { path: deleting.path });
      notify('medium', 'Moved to the Recycle Bin', deleting.path);
      setDeleting(null);
      onChanged?.();
    } catch (err) {
      notify('high', 'Could not move to the Recycle Bin', String(err));
      setDeleting(null);
    } finally {
      setBusy(false);
    }
  };

  const element = (
    <>
      <ContextMenu position={position} entries={entries} onClose={close} label={target ? `Actions for ${target.name}` : 'File actions'} />
      <Dialog
        open={renaming !== null}
        onClose={() => setRenaming(null)}
        busy={busy}
        title={`Rename ${renaming?.isDir ? 'folder' : 'file'}`}
        initialFocusRef={nameRef}
        width="sm"
        footer={
          <>
            <Button variant="ghost" onClick={() => setRenaming(null)} disabled={busy}>
              Cancel
            </Button>
            <Button variant="primary" loading={busy} onClick={() => void submitRename()} disabled={!newName.trim() || newName === renaming?.name}>
              Rename
            </Button>
          </>
        }
      >
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void submitRename();
          }}
        >
          <label className="flex flex-col gap-1.5 text-[12px] text-muted">
            New name
            <input
              ref={nameRef}
              className="field w-full"
              value={newName}
              onChange={(event) => setNewName(event.target.value)}
              onFocus={(event) => {
                // Select the name without its extension, like Explorer.
                const dot = event.target.value.lastIndexOf('.');
                event.target.setSelectionRange(0, dot > 0 && !renaming?.isDir ? dot : event.target.value.length);
              }}
              aria-invalid={renameError !== null}
              aria-describedby={renameError ? 'rename-error' : undefined}
            />
          </label>
          {renameError && (
            <p id="rename-error" className="mt-2 text-[12px] text-bad" role="alert">
              {renameError}
            </p>
          )}
        </form>
      </Dialog>
      <ConfirmDialog
        open={deleting !== null}
        tone="danger"
        busy={busy}
        title={`Move ${deleting?.isDir ? 'folder' : 'file'} to the Recycle Bin?`}
        body={
          <>
            <span className="selectable font-medium text-text">{deleting?.path}</span>
            {deleting?.sizeBytes !== undefined && ` (${formatBytes(deleting.sizeBytes)})`} will be moved to the Recycle Bin. You can restore it from there.
          </>
        }
        confirmLabel="Move to Recycle Bin"
        onCancel={() => setDeleting(null)}
        onConfirm={() => void confirmDelete()}
      />
    </>
  );

  /** Keyboard shortcuts for a focused file row (Del, F2, Enter, Alt+Enter). */
  const onRowKeyDown = (file: FileTarget, event: React.KeyboardEvent<HTMLElement>) => {
    if (event.key === 'Delete' && !/^[a-z]:\\?$/i.test(file.path)) {
      event.preventDefault();
      setDeleting(file);
    } else if (event.key === 'F2') {
      event.preventDefault();
      setRenaming(file);
      setNewName(file.name);
      setRenameError(null);
    } else if (event.key === 'Enter' && event.altKey) {
      event.preventDefault();
      run('file_properties', { path: file.path }, 'Could not open Properties');
    } else if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) {
      event.preventDefault();
      const rect = event.currentTarget.getBoundingClientRect();
      open(file, { x: rect.left + 24, y: rect.bottom - 4 });
    }
  };

  return { open, element, onRowKeyDown };
}
