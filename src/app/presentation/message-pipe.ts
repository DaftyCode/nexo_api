import { ChangeDetectorRef, DestroyRef, Pipe, PipeTransform, inject } from '@angular/core';
import { TranslocoService } from '@jsverse/transloco';
import { merge } from 'rxjs';
import { Lookup, readMessage, sayMessage } from '../domain/messages';

/** Finds keys in the catalog of the active language; `undefined` for a key it lacks. */
export function lookupOf(translator: TranslocoService): Lookup {
  return (key, params) => {
    const catalog = translator.getTranslation(translator.getActiveLang());
    return Object.hasOwn(catalog, key) ? translator.translate(key, params) : undefined;
  };
}

/**
 * Says a message of the backend in the active language: `{{ run.error | message:
 * run.errorText }}`. The second value is the message with its template and values, as the
 * backend writes it next to the English text (`errorText`, `reasonText`…); without it, the
 * text itself is looked up. A message given as the first value (`{text, template, params}`)
 * is read the same way. It follows changes of language.
 */
@Pipe({ name: 'message', pure: false })
export class MessagePipe implements PipeTransform {
  private readonly translator = inject(TranslocoService);
  private readonly lookup = lookupOf(this.translator);

  constructor() {
    // A change of language, or its catalog arriving, says the messages again.
    const view = inject(ChangeDetectorRef);
    const watching = merge(this.translator.langChanges$, this.translator.events$).subscribe(() =>
      view.markForCheck(),
    );
    inject(DestroyRef).onDestroy(() => watching.unsubscribe());
  }

  transform(value: unknown, said?: unknown): string {
    const message = readMessage(said) ?? readMessage(value);
    return message ? sayMessage(message, this.lookup) : '';
  }
}
