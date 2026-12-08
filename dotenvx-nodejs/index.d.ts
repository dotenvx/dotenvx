export type Environment = Record<string, string | undefined>;
export type Values = Record<string, string>;
export type EnvSource = { type: 'envFile'; value: string | URL } | { type: 'env'; value: string | Buffer };

export interface ConfigOptions {
  path?: string | URL | Array<string | URL>;
  envs?: EnvSource[];
  cwd?: string;
  processEnv?: Environment;
  overload?: boolean;
  override?: boolean;
  strict?: boolean;
  /** Run $(...) command substitution. Overrides DOTENV_EXEC and Dotenv.toml exec. */
  exec?: boolean;
  /** Expand ${VAR} references (default true). Overrides DOTENV_EXPAND and Dotenv.toml expand. */
  expand?: boolean;
  ignore?: string | string[];
  envKeysFile?: string | URL | Array<string | URL>;
  keyFiles?: string | URL | Array<string | URL>;
  convention?: 'nextjs' | 'flow' | 'rails';
  environment?: string;
  encoding?: 'utf8' | 'utf-8';
  quiet?: boolean;
  logLevel?: 'error' | 'warn' | 'info' | 'silent';
  resolveReferences?: boolean;
  no1Password?: boolean;
  noBitwarden?: boolean;
  noArmor?: boolean;
  noKeyring?: boolean;
  /** @deprecated Use noKeyring. */
  noNative?: boolean;
  token?: string;
}

export interface ParseOptions {
  processEnv?: Environment;
  privateKey?: string;
  overload?: boolean;
  /** Run $(...) command substitution. Overrides DOTENV_EXEC. */
  exec?: boolean;
  /** Expand ${VAR} references (default true). Overrides DOTENV_EXPAND. */
  expand?: boolean;
  override?: boolean;
  strict?: boolean;
  ignore?: string | string[];
  logLevel?: ConfigOptions['logLevel'];
}

export interface GetOptions extends ConfigOptions {
  all?: boolean;
  format?: 'eval' | 'eval-export' | 'shell' | 'colon';
}

export interface DotenvError extends Error {
  code: string;
  path?: string;
}

export interface ConfigResult {
  parsed: Values;
  error?: DotenvError;
}

/** Resolve synchronously and populate process.env (or processEnv). Fatal errors throw before injection. */
export function config(options?: ConfigOptions): ConfigResult;
/** Parse/expand/decrypt a string or Buffer without reading files or mutating the environment. */
export function parse(source: string | Buffer, options?: ParseOptions): Values;
/** Resolve synchronously without mutating the environment. Blocks during file and custody lookups; failures throw synchronously. */
export function get(key: string, options?: GetOptions): string | undefined;
export function get(key?: undefined, options?: GetOptions & { format?: undefined }): Values;
export function get(key: undefined, options: GetOptions & { format: NonNullable<GetOptions['format']> }): string;
/** Alias of get; getSync === get. */
export const getSync: typeof get;

declare const dotenvx: { config: typeof config; parse: typeof parse; get: typeof get; getSync: typeof getSync };
export default dotenvx;
