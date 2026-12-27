import { defineConfig } from "vite";
import { viteSingleFile } from "vite-plugin-singlefile";

// One self-contained HTML file: a view runs in a sandbox that loads nothing
// from outside itself.
export default defineConfig({
  plugins: [viteSingleFile()],
  build: {
    outDir: "build",
    emptyOutDir: true,
    target: "es2022",
    // The same input must give the same bytes, since CI compares a fresh
    // build with the committed file.
    sourcemap: false,
    reportCompressedSize: false,
    // Whole statements, each with its semicolon and line: the page is
    // committed, so it is scanned and compared like any other source.
    rolldownOptions: {
      output: { minify: { compress: true, mangle: true, codegen: false } },
    },
  },
});
