import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { FrameRights } from './FrameRights';

const calls: [string, unknown][] = [];
let state = 'off';
vi.mock('../../lib/bridge', () => ({
  invoke: async (command: string, args?: { on?: boolean }) => {
    calls.push([command, args]);
    if (command === 'app_is_elevated') return false;
    if (command === 'overlay_set_frame_rights') state = args?.on ? 'afterSignIn' : 'off';
    return { state, command: 'Add-LocalGroupMember' };
  },
}));

describe('the permission to count frames', () => {
  beforeEach(() => {
    calls.length = 0;
    state = 'off';
  });

  it('is offered while the frame rate is missing, and says what comes next', async () => {
    render(<FrameRights wanted counted={false} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Give permission' }));
    await screen.findByText('Almost done');
    expect(calls).toContainEqual(['overlay_set_frame_rights', { on: true }]);
  });

  it('is not mentioned where nobody needs it', async () => {
    const { container } = render(<FrameRights wanted={false} counted={false} />);
    await waitFor(() => expect(calls.length).toBe(2));
    expect(container.textContent).toBe('');
  });

  it('can be taken back', async () => {
    state = 'on';
    render(<FrameRights wanted counted />);
    fireEvent.click(await screen.findByRole('button', { name: 'Take it back' }));
    await waitFor(() => expect(calls).toContainEqual(['overlay_set_frame_rights', { on: false }]));
  });
});
