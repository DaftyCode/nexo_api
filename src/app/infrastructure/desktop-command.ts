import { InvokeArgs, InvokeOptions, invoke as tauriInvoke } from '@tauri-apps/api/core';
import { ApiFailure } from '../application/ports';
import { readMessage } from '../domain/messages';

/**
 * A failure of a command of the desktop app as the application reads failures: its English
 * text and, when Nexo wrote it (`{text, template, params}`), the message to translate.
 */
export function desktopFailure(error: unknown, code = 'desktop'): ApiFailure {
  const said = readMessage(error);
  return new ApiFailure(
    said?.text ?? String(error),
    code,
    0,
    undefined,
    said?.template ? said : undefined,
  );
}

/** Calls a command of the desktop app; its failure comes as an `ApiFailure`. */
export async function invoke<T>(
  command: string,
  args?: InvokeArgs,
  options?: InvokeOptions,
): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args, options);
  } catch (error) {
    throw desktopFailure(error);
  }
}
