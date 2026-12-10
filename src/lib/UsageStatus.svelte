<script lang="ts">
  import { t } from "./i18n";
  import { signIn, type UsageStatus } from "./ipc";

  let { service, status }: { service: string; status: UsageStatus | null } = $props();
  const cliNames: Record<string, string> = { claude: "Claude Code", codex: "Codex CLI", grok: "Grok CLI" };
  const cli = $derived(cliNames[service]);
  let signingIn = $state(false);
  let loginError = $state("");

  async function login() {
    signingIn = true;
    loginError = "";
    try {
      await signIn(service);
    } catch (error) {
      loginError = error === "not_installed" ? "common.cliNotInstalled" : "common.cliLoginFailed";
    } finally {
      signingIn = false;
    }
  }
</script>

{#if cli && status === "unauthorized"}
  <div class="prompt">
    <span>{$t("common.cliSignInRequired", { cli })}</span>
    <button type="button" onclick={login} disabled={signingIn}>
      {$t(signingIn ? "settings.signingIn" : "common.cliSignIn")}
    </button>
    {#if loginError}
      <span role="status">{$t(loginError, { cli })}</span>
    {/if}
  </div>
{:else if status !== "ok"}
  <span>
    {status === "not_installed" && cli ? $t("common.cliNotInstalled", { cli })
      : status === "not_running" ? $t("common.antigravityNotRunning")
      : status === "error" ? $t("common.usageUnavailable")
      : status === "unauthorized" ? $t("common.sessionExpired")
      : status === null ? $t("common.loading")
      : $t("common.notLoggedIn")}
  </span>
{/if}

<style>
  .prompt {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
  }
  button {
    border: 1px solid rgb(var(--border));
    border-radius: 5px;
    padding: 2px 7px;
    color: rgb(var(--fg));
    background: rgb(var(--panel));
    font: inherit;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.6;
    cursor: default;
  }
</style>
