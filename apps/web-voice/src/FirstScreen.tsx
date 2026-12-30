import { logo } from "@heem/assets/logo";

/** Shows until it is known whose this browser is, and says only that it connects. */
export function FirstScreen() {
  return (
    <main className="flex min-h-[100dvh] flex-col items-center justify-center gap-4 p-6 text-center">
      <img src={logo.icon} alt="" width={72} height={72} />
      <h1 className="type-title">Heem</h1>
      <p className="type-body m-[0] text-text-2" role="status">
        Connecting…
      </p>
    </main>
  );
}
