<script lang="ts">
  import { api } from '$lib/api';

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
  <label>Email<input type="email" autocomplete="username" required bind:value={email} disabled={busy} /></label>
  <label>Password<input type="password" autocomplete="current-password" required bind:value={password} disabled={busy} /></label>
  {#if error}<div class="warn">{error}</div>{/if}
  <button class="btn gold" type="submit" disabled={busy}>{busy ? 'Signing in…' : 'Sign in'}</button>
  <p>Kept in Windows Credential Manager, never in a file.</p>
</form>

<style>
  form {
    padding-top: 4px;
  }
  h1 {
    font-size: 13px;
    font-weight: 600;
    margin-bottom: 4px;
  }
  label {
    display: block;
    margin-top: 10px;
    font-size: 11px;
    color: var(--tx2);
  }
  input {
    display: block;
    width: 100%;
    margin-top: 4px;
    height: 32px;
    border-radius: 6px;
    background: var(--tile);
    border: 1px solid var(--line);
    padding: 0 10px;
    font-size: 13px;
    outline: none;
    user-select: text;
  }
  input:focus {
    border-color: var(--gold);
  }
  .btn {
    width: 100%;
    margin-top: 14px;
  }
  p {
    font-size: 12px;
    color: var(--tx2);
    margin-top: 10px;
  }
</style>
