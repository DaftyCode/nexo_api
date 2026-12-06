import { ChangeDetectionStrategy, Component, signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { TranslocoService } from '@jsverse/transloco';
import { firstValueFrom } from 'rxjs';
import { ApiFailure } from '../application/ports';
import { Message } from '../domain/messages';
import { testProviders } from '../testing/providers';
import { MessagePipe, lookupOf } from './message-pipe';
import { StatusStore } from './state/state-context';

const missing: Message = {
  text: 'The redis module is not installed',
  template: 'The {module} module is not installed',
  params: { module: 'redis' },
};

@Component({
  imports: [MessagePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `<p>{{ error() | message: said() }}</p>`,
})
class Shown {
  readonly error = signal<unknown>('');
  readonly said = signal<unknown>(undefined);
}

describe('messages of the backend on screen', () => {
  const show = async (error: unknown, said?: unknown) => {
    TestBed.configureTestingModule({ providers: testProviders(), imports: [Shown] });
    const fixture = TestBed.createComponent(Shown);
    fixture.componentInstance.error.set(error);
    fixture.componentInstance.said.set(said);
    await fixture.whenStable();
    const text = () => (fixture.nativeElement as HTMLElement).textContent?.trim();
    return { fixture, text };
  };
  // The Spanish catalog is there, as once its chunk has loaded; the change of language alone
  // says the messages again.
  const spanish = async (fixture: { whenStable(): Promise<unknown> }) => {
    const translator = TestBed.inject(TranslocoService);
    await firstValueFrom(translator.load('es'));
    translator.setActiveLang('es');
    await fixture.whenStable();
  };

  it('says a message from its template and values, in the active language', async () => {
    const { fixture, text } = await show(missing.text, missing);
    expect(text()).toBe('The redis module is not installed');
    await spanish(fixture);
    expect(text()).toBe('El módulo redis no está instalado');
  });

  it('reads a message given as the value itself, and English text that is a key', async () => {
    const { fixture, text } = await show(missing);
    await spanish(fixture);
    expect(text()).toBe('El módulo redis no está instalado');
    fixture.componentInstance.error.set('Choose a masking set');
    fixture.componentInstance.said.set(null);
    await fixture.whenStable();
    expect(text()).toBe('Elige un conjunto de enmascarado');
  });

  it("keeps a server's words, and shows nothing without a message", async () => {
    const { fixture, text } = await show('ERROR: relation "x" does not exist');
    await spanish(fixture);
    expect(text()).toBe('ERROR: relation "x" does not exist');
    fixture.componentInstance.error.set(undefined);
    await fixture.whenStable();
    expect(text()).toBe('');
  });

  it('finds only the keys the active catalog has', async () => {
    await show('');
    const lookup = lookupOf(TestBed.inject(TranslocoService));
    expect(lookup('No such key in any catalog', {})).toBeUndefined();
    expect(lookup('The {{module}} module is not installed', { module: 'x' })).toBe(
      'The x module is not installed',
    );
  });

  it('describes a failure of the backend in the active language', async () => {
    await show('');
    const translator = TestBed.inject(TranslocoService);
    await firstValueFrom(translator.load('es'));
    const status = new StatusStore(translator);
    const failure = new ApiFailure(missing.text, 'validation', 400, undefined, missing);
    expect(status.describe(failure)).toBe('The redis module is not installed');
    translator.setActiveLang('es');
    expect(status.describe(failure)).toBe('El módulo redis no está instalado');
    expect(status.describe(new ApiFailure('Gone', 'not_found', 404))).toBe('error.not_found');
    expect(new StatusStore().describe(failure)).toBe(missing.text);
    expect(status.describe(new Error('plain'))).toBe('plain');
  });
});
