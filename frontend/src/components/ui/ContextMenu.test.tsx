import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { ContextMenu } from './ContextMenu';
import { nextEnabledIndex } from './menu';
import type { MenuEntry } from './menu';

function entries(onOpen = vi.fn(), onDelete = vi.fn(), onCopy = vi.fn()): MenuEntry[] {
  return [
    { id: 'open', label: 'Open', onSelect: onOpen },
    { id: 'rename', label: 'Rename', disabled: true },
    { kind: 'separator', id: 'sep' },
    {
      id: 'copy',
      label: 'Copy as',
      submenu: [
        { id: 'path', label: 'Path', onSelect: onCopy },
        { id: 'name', label: 'Name' },
      ],
    },
    { id: 'delete', label: 'Delete', danger: true, onSelect: onDelete },
  ];
}

describe('nextEnabledIndex', () => {
  it('skips separators and disabled items and wraps around', () => {
    const list = entries();
    expect(nextEnabledIndex(list, -1, 1)).toBe(0);
    expect(nextEnabledIndex(list, 0, 1)).toBe(3);
    expect(nextEnabledIndex(list, 4, 1)).toBe(0);
    expect(nextEnabledIndex(list, 0, -1)).toBe(4);
  });

  it('returns -1 when nothing is enabled', () => {
    expect(nextEnabledIndex([{ kind: 'separator', id: 's' }], -1, 1)).toBe(-1);
  });
});

describe('ContextMenu', () => {
  it('moves with arrow keys and activates with Enter', () => {
    const onDelete = vi.fn();
    const onClose = vi.fn();
    render(<ContextMenu position={{ x: 10, y: 10 }} entries={entries(vi.fn(), onDelete)} onClose={onClose} label="File" />);
    const menu = screen.getByRole('menu', { name: 'File' });
    // Starts on "Open"; Down skips disabled + separator to "Copy as", then "Delete".
    fireEvent.keyDown(menu, { key: 'ArrowDown' });
    fireEvent.keyDown(menu, { key: 'ArrowDown' });
    expect(menu.getAttribute('aria-activedescendant')).toBe('File-delete');
    fireEvent.keyDown(menu, { key: 'Enter' });
    expect(onDelete).toHaveBeenCalledOnce();
    expect(onClose).toHaveBeenCalled();
  });

  it('opens a submenu with ArrowRight and selects inside it', async () => {
    const onCopy = vi.fn();
    render(<ContextMenu position={{ x: 10, y: 10 }} entries={entries(vi.fn(), vi.fn(), onCopy)} onClose={vi.fn()} label="File" />);
    const menu = screen.getByRole('menu', { name: 'File' });
    fireEvent.keyDown(menu, { key: 'End' });
    fireEvent.keyDown(menu, { key: 'ArrowUp' });
    fireEvent.keyDown(menu, { key: 'ArrowRight' });
    const sub = await screen.findByRole('menu', { name: 'File-copy' });
    await act(async () => {
      fireEvent.keyDown(sub, { key: 'Enter' });
    });
    expect(onCopy).toHaveBeenCalledOnce();
  });

  it('jumps by type-ahead and closes on Escape', () => {
    const onClose = vi.fn();
    render(<ContextMenu position={{ x: 10, y: 10 }} entries={entries()} onClose={onClose} label="File" />);
    const menu = screen.getByRole('menu', { name: 'File' });
    fireEvent.keyDown(menu, { key: 'd' });
    expect(menu.getAttribute('aria-activedescendant')).toBe('File-delete');
    fireEvent.keyDown(menu, { key: 'Escape' });
    expect(onClose).toHaveBeenCalled();
  });

  it('ignores clicks on disabled items', () => {
    const onClose = vi.fn();
    render(<ContextMenu position={{ x: 10, y: 10 }} entries={entries()} onClose={onClose} label="File" />);
    fireEvent.click(screen.getByText('Rename'));
    expect(onClose).not.toHaveBeenCalled();
  });
});
