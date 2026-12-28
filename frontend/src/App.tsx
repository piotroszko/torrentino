import { health as fetchHealth, type Health } from "./api/generated/http";
import { createSignal, onSettled, Show } from "solid-js";

async function getHealth(): Promise<Health> {
  const result = await fetchHealth();
  if (result.data === undefined) {
    throw new Error(`API request failed (${result.response?.status ?? "network error"})`);
  }
  return result.data;
}

export function App() {
  const [health, setHealth] = createSignal<Health>();
  const [failed, setFailed] = createSignal(false);
  onSettled(() => {
    getHealth().then(setHealth, () => setFailed(true));
  });

  return (
    <main class="page">
      <header class="topbar">
        <a class="wordmark" href="/" aria-label="Torrentino home">
          torrentino<span>.</span>
        </a>
        <span class="environment">LOCAL WORKSPACE</span>
      </header>
      <section class="intro" aria-labelledby="page-title">
        <p class="eyebrow">PROJECT WORKSPACE</p>
        <h1 id="page-title">A clean start.</h1>
        <p class="lede">
          Your Rust API and SolidJS app are connected and ready for the product-specific work.
        </p>
        <div class="service-card" aria-live="polite">
          <span class="service-label">{health()?.appName ?? "Backend API"}</span>
          <Show
            when={health()}
            fallback={
              <span class="status pending">
                <i />
                {failed() ? "Offline" : "Checking"}
              </span>
            }
          >
            <span class="status">
              <i />
              Online
            </span>
          </Show>
        </div>
        <Show when={failed()}>
          <p class="hint">
            Start the API with <code>make dev-backend</code>.
          </p>
        </Show>
      </section>
      <footer>Rust · Axum · OpenAPI · SolidJS</footer>
    </main>
  );
}
