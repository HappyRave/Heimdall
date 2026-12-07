<script lang="ts">
  import { api } from '#lib/api.ts';

  let email = $state('');
  let password = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = null;
    try {
      await api.signIn(email.trim(), password);
      password = '';
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }
</script>

<form onsubmit={submit}>
  <h1>Sign in with Polestar ID</h1>
  <label>Email<input class="field" type="email" autocomplete="username" required bind:value={email} disabled={busy} /></label>
  <label>Password<input class="field" type="password" autocomplete="current-password" required bind:value={password} disabled={busy} /></label>
  {#if error}<div class="banner warn" role="alert">{error}</div>{/if}
  <button class="btn gold" type="submit" disabled={busy}>{busy ? 'Signing in…' : 'Sign in'}</button>
  <p class="note">Kept in Windows Credential Manager, never in a file.</p>
</form>

<style>
  h1 {
    font-size: 13px;
    font-weight: 600;
  }
  label {
    display: block;
    margin-top: 12px;
    font-size: 11px;
    color: var(--tx2);
  }
  input {
    display: block;
    width: 100%;
    margin-top: 6px;
    height: 32px;
    padding: 0 10px;
    font-size: 13px;
    user-select: text;
  }
  .btn {
    width: 100%;
    margin-top: 12px;
  }
</style>
