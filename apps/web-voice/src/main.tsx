import "./styles.css";
import { isMeasuringPage } from "./measure/isMeasuringPage";

// The app already does things when its code is read, such as clearing old
// notifications. So a page that only measures must not read it.
if (isMeasuringPage(window.location.href)) import("./measure/figure");
else import("./startApp");
