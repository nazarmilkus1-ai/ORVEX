/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly VITE_ORVEX_API_BASE_URL?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
