import { bootstrapApplication } from "@angular/platform-browser";
import { AppComponent } from "./app/app.component";

// The engine file is copied to /wasm by the "assets" entry in angular.json, the place the chart
// package loads it from by default, so nothing needs to be initialised here.
bootstrapApplication(AppComponent).catch((error: unknown) => console.error(error));
