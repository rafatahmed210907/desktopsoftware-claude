import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import type { IcloudAccount as Account } from '../../types/widgets';
import { IcloudAccount } from './IcloudAccount';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn(), insideTauri: false, bridgeAvailable: true }));
const call = vi.mocked(invoke);

const out: Account = { available: true, account: null, on: false, ended: false };
const signedIn: Account = { available: true, account: 'ada@example.com', on: true, ended: false };

/** `answers`: what the commands say, one after the other. */
function open(first: Account, answers: Record<string, unknown[]> = {}) {
  let account = first;
  call.mockReset();
  call.mockImplementation(async (command) => {
    if (command === 'widgets_icloud') return account;
    const answer = answers[command]?.shift();
    if (answer instanceof Error) throw answer;
    if (answer === 'done') account = signedIn;
    if (command === 'widgets_icloud_sign_out') account = out;
    return answer;
  });
  render(<IcloudAccount />);
}
const button = (name: string) => screen.getByRole('button', { name });
const type = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });

async function password() {
  await screen.findByLabelText('Password');
  type('Email of your Apple Account', 'ada@example.com');
  type('Password', 'secret');
  fireEvent.click(button('Sign in'));
}

describe('the Apple Account of the widgets', () => {
  afterEach(cleanup);

  it('signs in with a password and a code', async () => {
    open(out, { widgets_icloud_sign_in: ['code'], widgets_icloud_code: [new Error('Apple did not accept that code.'), 'code', 'done'] });
    await password();
    expect(call).toHaveBeenCalledWith('widgets_icloud_sign_in', { account: 'ada@example.com', password: 'secret' });
    await screen.findByLabelText('Six-digit code');
    expect(button('Continue')).toBeDisabled();
    type('Six-digit code', '12x3 456');
    fireEvent.click(button('Continue'));
    expect(await screen.findByRole('alert')).toHaveTextContent('Apple did not accept that code.');
    expect(call).toHaveBeenCalledWith('widgets_icloud_code', { code: '123 456' });
    fireEvent.click(button('Send another code'));
    await waitFor(() => expect(call).toHaveBeenCalledWith('widgets_icloud_code', { code: '' }));
    await waitFor(() => expect(screen.getByLabelText('Six-digit code')).toBeEnabled());
    type('Six-digit code', '654321');
    fireEvent.click(button('Continue'));
    expect(await screen.findByText('ada@example.com')).toBeInTheDocument();
  });

  it('forgets the password at once, also when Apple does not accept it', async () => {
    open(out, { widgets_icloud_sign_in: [new Error('No')] });
    await password();
    expect(screen.getByLabelText('Password')).toHaveValue('');
    await screen.findByRole('alert');
    expect(screen.getByLabelText('Password')).toHaveValue('');
  });

  it('asks before signing out', async () => {
    open(signedIn);
    fireEvent.click(await screen.findByRole('button', { name: 'Sign out' }));
    expect(call).not.toHaveBeenCalledWith('widgets_icloud_sign_out');
    fireEvent.click(screen.getAllByRole('button', { name: 'Sign out' }).at(-1)!);
    expect(await screen.findByLabelText('Password')).toBeInTheDocument();
  });

  it('says what is the matter', async () => {
    open({ ...signedIn, ended: true });
    expect(await screen.findByText('Apple wants you to sign in again.')).toBeInTheDocument();
    cleanup();
    open({ ...out, available: false });
    expect(await screen.findByText('This version of the app comes without iCloud.')).toBeInTheDocument();
  });
});
