// @ts-check
import { defineConfig } from 'astro/config';

export default defineConfig({
  site: 'https://handdown.dev',
  trailingSlash: 'always',
  // Directory output: /start/ -> dist/start/index.html, /zh-tw/ -> dist/zh-tw/index.html
  build: {
    format: 'directory',
  },
});