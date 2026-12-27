// Register rdsh_inspect at ToolRuntime construction before it is exposed.
// Version/source mismatch aborts module loading.
import { registerHooks } from 'node:module';
import { readFileSync, realpathSync, rmSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { basename, dirname } from 'node:path';
import { createHash } from 'node:crypto';
import { installToolBoundary } from './tool-isolation.mjs';

const adapters = Object.freeze({
  'dsh-tools-0.2.0-rc.2': '40f47709337c3c205d4e09e647f8588f4977e66f6d52f019b3cc7ef81159d84f',
  'dsh-tools-0.2.1-alpha.1': '2e9b6a72ba6b917197965c08eb894d4e8d01dc6f81e0e1c9870a5ae8514687a7',
  'dsh-tools-0.2.1-alpha.3': '614e4f50fff440f3f80cbe047148f7ad0ef2807ca27379e57f7e4f57925642cf',
  'dsh-tools-0.2.1-rc.3': '1e53932e7c4213ea24a7d87f06960b7a7702cb21f8a5741c97242b4a470a442a',
  'dsh-tools-0.2.1-rc.4': '1e53932e7c4213ea24a7d87f06960b7a7702cb21f8a5741c97242b4a470a442a',
  // Preload-only: the launcher never selects 0.2.1-rc.5 (it is not in
  // AUDITED_ADAPTERS), but plugins/rdsh-mcp-exposure pins that release in its
  // devDependencies and its guarded test runs this preload under it. The entry
  // file is byte-identical to the audited 0.2.1-rc.3 and rc.4.
  'dsh-tools-0.2.1-rc.5': '1e53932e7c4213ea24a7d87f06960b7a7702cb21f8a5741c97242b4a470a442a',
  'dsh-tools-0.2.2-alpha.2': '1889cbf718d64518dd83245d4dba1e1f080b2c5326259c3ed5b1be7a7666a2bd',
  'dsh-tools-0.2.2-alpha.3': '1889cbf718d64518dd83245d4dba1e1f080b2c5326259c3ed5b1be7a7666a2bd',
  'dsh-tools-0.2.2-rc.1': '1889cbf718d64518dd83245d4dba1e1f080b2c5326259c3ed5b1be7a7666a2bd',
  'dsh-tools-0.2.2-rc.2': 'bf71a6ce1e95c5dfba06be7f69827bab19c5d2d9cf272875d92013ba2a8dadb0',
  'dsh-tools-0.2.2-rc.3': 'bf71a6ce1e95c5dfba06be7f69827bab19c5d2d9cf272875d92013ba2a8dadb0',
  'dsh-tools-0.2.2-rc.4': 'bf71a6ce1e95c5dfba06be7f69827bab19c5d2d9cf272875d92013ba2a8dadb0',
  'dsh-tools-0.2.2-rc.5': 'bf71a6ce1e95c5dfba06be7f69827bab19c5d2d9cf272875d92013ba2a8dadb0',
  'dsh-tools-0.4.0-rc.1': 'eb3d4e10ef64681bb37c9a21d3756e58034779292d3a10f4b962e93da9950c87',
});
// The boundary installs itself from the tool runtime's constructor. Each
// upstream line moves that constructor around, so the anchor is per adapter:
// 0.2.0-rc.2 through 0.2.1-rc.4 assign maxParallelSubCalls in the PTC runtime,
// while 0.2.2 moved the service onto Cordis and names it in super().
const LEGACY_CONSTRUCTOR =
  '\t\tthis.maxParallelSubCalls = resolveMaxParallelSubCalls(config.maxParallelSubCalls);';
const constructors = Object.freeze({
  // The legacy line shares the anchor below; keeping the explicit key that
  // main shipped preserves the 0.2.1-rc.5 preload-only behaviour.
  'dsh-tools-0.2.1-rc.5': '\t\tsuper(ctx, "tools");',
  'dsh-tools-0.2.2-alpha.2': '\t\tsuper(ctx, "tools");',
  'dsh-tools-0.2.2-alpha.3': '\t\tsuper(ctx, "tools");',
  'dsh-tools-0.2.2-rc.1': '\t\tsuper(ctx, "tools");',
  'dsh-tools-0.2.2-rc.2': '\t\tsuper(ctx, "tools");',
  'dsh-tools-0.2.2-rc.3': '\t\tsuper(ctx, "tools");',
  'dsh-tools-0.2.2-rc.4': '\t\tsuper(ctx, "tools");',
  'dsh-tools-0.2.2-rc.5': '\t\tsuper(ctx, "tools");',
  'dsh-tools-0.4.0-rc.1': '\t\tsuper(ctx, "tools");',
});

const language = (() => {
  const value = (process.env.RDSH_SECURITY_LANG || process.env.RDSH_LANG || 'en').toLowerCase();
  if (value === 'zh' || value.startsWith('zh-') || value.startsWith('zh_')) return 'zh';
  if (value === 'ja' || value.startsWith('ja-') || value.startsWith('ja_')) return 'ja';
  return 'en';
})();
const messages = Object.freeze({
  INVALID_APPROVED_FILES: Object.freeze({ en: 'invalid approved file list', zh: '批准的文件列表无效', ja: '承認済みファイル一覧が無効です' }),
  UNKNOWN_ADAPTER: Object.freeze({ en: 'unsupported execution adapter', zh: '不支持的执行适配器', ja: '対応していない実行アダプターです' }),
  UNSUPPORTED_RUNTIME: Object.freeze({ en: 'unsupported tool runtime; refusing unguarded execution', zh: '不支持的工具运行时；拒绝不受保护的执行', ja: '対応していないツールランタイムです。保護されない実行を拒否します' }),
  RUNTIME_CHANGED: Object.freeze({ en: 'tool runtime changed during loading', zh: '工具运行时在加载期间发生变化', ja: '読み込み中にツールランタイムが変更されました' }),
  RUNTIME_RESOLUTION_MISMATCH: Object.freeze({ en: 'a dependency resolved a different tool runtime', zh: '依赖项解析到了不同的工具运行时', ja: '依存パッケージが別のツールランタイムを解決しました' }),
  UNSUPPORTED_CONSTRUCTOR: Object.freeze({ en: 'unsupported runtime constructor', zh: '不支持的运行时构造函数', ja: '対応していないランタイムコンストラクターです' }),
});
const securityError = code => new Error(`RDSH_SECURITY[${code}]: ${messages[code][language]}`);
// Keep legacy direct probes compatible across the 0.2.0-rc.2 and 0.2.2-rc.5
// cohorts; launchers select an explicit adapter via RDSH_TOOL_ADAPTER.
if (process.env.RDSH_TOOL_ADAPTER !== undefined && adapters[process.env.RDSH_TOOL_ADAPTER] === undefined)
  throw securityError('UNKNOWN_ADAPTER');
const runtime = realpathSync(process.env.RDSH_TOOL_RUNTIME);
const workspace = realpathSync(process.env.RDSH_SECURE_WORKSPACE);
let approvedFiles;
try { approvedFiles = JSON.parse(process.env.RDSH_SHARED_FILES || '[]'); }
catch (cause) { throw new Error(securityError('INVALID_APPROVED_FILES').message, { cause }); }
if (!Array.isArray(approvedFiles)) throw securityError('INVALID_APPROVED_FILES');
const sharedFiles = Object.freeze(approvedFiles);
const digest = bytes => createHash('sha256').update(bytes).digest('hex');
const runtimeDigest = digest(readFileSync(runtime));
const selectedAdapter = process.env.RDSH_TOOL_ADAPTER
  ?? (runtimeDigest === adapters['dsh-tools-0.4.0-rc.1']
    ? 'dsh-tools-0.4.0-rc.1'
    : runtimeDigest === adapters['dsh-tools-0.2.2-rc.5']
      ? 'dsh-tools-0.2.2-rc.5'
      : 'dsh-tools-0.2.0-rc.2');
const expected = adapters[selectedAdapter];
if (runtimeDigest !== expected) throw securityError('UNSUPPORTED_RUNTIME');
const target = pathToFileURL(runtime).href;
const key = Symbol.for('rdsh.tool-boundary.install');
Object.defineProperty(globalThis, key, { value: tools => installToolBoundary(tools, { workspace, sharedFiles }), writable: false, configurable: false });
registerHooks({
  resolve(specifier, context, nextResolve) {
    const resolved = nextResolve(specifier, context);
    if (specifier === '@deepseek-ai/dsh-tools' && resolved.url !== target)
      throw securityError('RUNTIME_RESOLUTION_MISMATCH');
    return resolved;
  },
  load(url, context, nextLoad) {
    const loaded = nextLoad(url, context);
    if (url !== target) return loaded;
    const source = typeof loaded.source === 'string' ? loaded.source : Buffer.from(loaded.source).toString('utf8');
    if (digest(source) !== expected) throw securityError('RUNTIME_CHANGED');
    const marker = constructors[selectedAdapter] ?? LEGACY_CONSTRUCTOR;
    if (source.split(marker).length !== 2) throw securityError('UNSUPPORTED_CONSTRUCTOR');
    const patched = source
      .replace(marker, marker + '\n\t\tglobalThis[Symbol.for("rdsh.tool-boundary.install")](this);');
    return { ...loaded, source: patched };
  },
});

// Clean only the launcher's private temp directory, never a source checkout.
// TMPDIR moves where the launcher creates it.
const ownDirectory = fileURLToPath(new URL('.', import.meta.url));
const temporaryRoots = ['/tmp', process.env.TMPDIR].filter(Boolean).flatMap(root => {
  try { return [realpathSync(root)]; } catch { return []; }
});
if (/^rdsh-tool-security-[0-9a-f]{48}$/.test(basename(ownDirectory))
    && temporaryRoots.includes(dirname(ownDirectory))) {
  process.once('exit', () => { try { rmSync(ownDirectory, { recursive: true, force: true }); } catch {} });
}
