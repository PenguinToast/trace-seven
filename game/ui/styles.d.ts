// esbuild gives each CSS Module its own class and keyframe names.
declare module '*.module.css' {
  const classes: Readonly<Record<string, string>>
  export = classes
}
