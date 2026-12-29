// Dev only: the page "About you" full screen, against the fake. ?scheme=dark
import { HeemIconProvider } from "@heem/assets/icons";
import { Backdrop, ReducedMotionProvider } from "@heem/ui";
import { createRoot } from "react-dom/client";
import { PageScroll } from "../../frame/PageSaveBar";
import "../../styles.css";
import "../../frame/screen.css";
import { AboutYouPage } from "./AboutYouPage";
import { createFakeAboutYouApi } from "./api";

const params = new URLSearchParams(window.location.search);
const api = createFakeAboutYouApi();

const root = document.getElementById("root");
if (root) {
  document.documentElement.classList.add(params.get("scheme") ?? "light");
  createRoot(root).render(
    <div className="compact accent-tide bg-bg text-text">
      <ReducedMotionProvider reduced>
        <HeemIconProvider>
          <Backdrop className="flex h-screen flex-col">
            <PageScroll>
              <AboutYouPage api={api} />
            </PageScroll>
          </Backdrop>
        </HeemIconProvider>
      </ReducedMotionProvider>
    </div>,
  );
}
