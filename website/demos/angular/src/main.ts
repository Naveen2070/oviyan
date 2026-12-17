import { bootstrapApplication } from "@angular/platform-browser";
import { AppComponent } from "./app.component";

bootstrapApplication(AppComponent).catch((error: unknown) => console.error(error));

// The docs page puts this demo in an iframe: tell it how tall the content is, so the frame
// fits it exactly and never shows a scrollbar of its own.
if (window.parent !== window) {
  const report = () =>
    window.parent.postMessage({ type: "oviyan-height", height: document.body.offsetHeight }, window.location.origin);
  new ResizeObserver(report).observe(document.body);
  report();
}
