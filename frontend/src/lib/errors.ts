import { told } from '../lang/say';

/** What went wrong, in words for the user: without "BridgeError:" or "Error:" in front. */
export function messageOf(error: unknown): string {
  return told(plainMessage(error)) || 'Something went wrong.';
}

/** As the backend said it, in English. */
function plainMessage(error: unknown): string {
  const text = error instanceof Error ? error.message : String(error);
  return text.replace(/^(?:\w*Error:\s*)+/, '').trim();
}

/** The user stopped it: nothing failed, so nothing to alarm about. */
export function wasCancelled(error: unknown): boolean {
  return /\bcancell?ed\b/i.test(plainMessage(error));
}
