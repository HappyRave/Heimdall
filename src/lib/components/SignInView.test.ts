// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api.ts';
import SignInView from './SignInView.svelte';

vi.mock('#lib/api.ts', () => ({ api: { signIn: vi.fn() } }));
const signIn = vi.mocked(api.signIn);

describe('SignInView', () => {
  // A block body: a function returned from beforeEach would run as its teardown.
  beforeEach(() => {
    signIn.mockReset();
  });

  async function fill(email: string, password: string) {
    render(SignInView);
    const [mail, pass] = [screen.getByLabelText('Email'), screen.getByLabelText('Password')] as HTMLInputElement[];
    await fireEvent.input(mail, { target: { value: email } });
    await fireEvent.input(pass, { target: { value: password } });
    return { mail, pass, button: screen.getByRole('button') as HTMLButtonElement };
  }

  it('signs in with the trimmed email and forgets the password afterwards', async () => {
    let done!: () => void;
    signIn.mockReturnValue(new Promise<void>((r) => (done = r)));
    const { pass, button } = await fill('  me@example.com ', 'pw');
    await fireEvent.submit(button.form!);
    expect(signIn).toHaveBeenCalledWith('me@example.com', 'pw');
    expect(button.textContent).toBe('Signing in…');
    expect(button.disabled && pass.disabled).toBe(true);
    done();
    await vi.waitFor(() => expect(button.disabled).toBe(false));
    expect(pass.value).toBe('');
  });

  it('shows why a sign-in failed and keeps the password to retry', async () => {
    signIn.mockRejectedValue('Wrong email or password');
    const { pass, button } = await fill('me@example.com', 'pw');
    await fireEvent.submit(button.form!);
    expect((await screen.findByRole('alert')).textContent).toBe('Wrong email or password');
    expect(pass.value).toBe('pw');
    expect(button.disabled).toBe(false);
  });
});
