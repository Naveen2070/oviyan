# Oviyan showcase

Three small dashboards that show Oviyan charts working, each built three ways: plain HTML/JS/CSS,
React and Angular. All values are generated sample data (`shared/data.js`), not measurements.

| Dashboard          | What it shows                                                                            |
| ------------------ | ---------------------------------------------------------------------------------------- |
| Plant monitor      | Filled power area under two lines, time axis in India time, three y axes, zoom, pan, slider, grouped tooltip, legend toggle |
| Energy report      | Bars and a line on one chart, category axis, legend toggle kept in step with checkboxes  |
| High-rate explorer | Three linked charts of 1,000,000 points each, wheel zoom, drag pan, slider               |

## Run

From the repo root, after `pnpm setup:all`:

```bash
pnpm showcase:vanilla    # Vite dev server
pnpm showcase:react      # Vite dev server
pnpm showcase:angular    # ng serve
pnpm showcase:build      # production build of all three
```

## Layout

- `shared/`: sample data generators and `theme.css`, the one stylesheet all three apps use.
- `vanilla/`, `react/`, `angular/`: one app each, with its own README.

## Using it outside this repo

The apps depend on the packages with `workspace:*`. After `@oviyan/chart`, `@oviyan/react` and
`@oviyan/angular` are published, replace those entries with the published version numbers. The Angular
app sets `preserveSymlinks` only because the workspace links a local build; an npm install does not
need it.
