import type { DeskItem, WidgetOptions, WidgetStatus } from '../types/widgets';
import { WIDGET_DEFAULTS } from './widgetDefaults';

// Made-up widgets for the browser preview, which can't start programs.
// `&windows=10` shows the page as Windows 10 does, `&laptop=1` as a laptop.
// The pictures come from public/widget-preview/{dark,light}, the output of
// `smooth --render layers` (git-ignored); without them the preview stays empty.
// A wallpaper.jpg in the same folder stands in for the one of the desktop.
const query = new URLSearchParams(window.location.search);
/** It sends the keys of a card in alphabetical order. */
const asTheBackend = (options: WidgetOptions): WidgetOptions => ({
  ...options,
  desktopItems: options.desktopItems.map((item) => Object.fromEntries(Object.entries(item).sort(([a], [b]) => (a < b ? -1 : 1))) as unknown as DeskItem),
});
const status: WidgetStatus = {
  support: query.get('windows') === '10' ? 'windows10' : 'full',
  windowsBuild: query.get('windows') === '10' ? 19045 : 26100,
  hasBattery: query.has('laptop'),
  available: true,
  smoothVersion: '0.6.0',
  running: false,
  trial: false,
  transparency: query.get('transparency') !== '0',
  taskbarHidden: false,
  startWithWindows: false,
  // `&lock=spotlight` shows what the page says when Windows chooses the picture.
  lockScreen: (query.get('lock') as WidgetStatus['lockScreen']) ?? 'picture',
  trayIcons: 0,
  screens: [
    { key: 'DISPLAY#ACR0B96#1', number: 1, name: 'EK220Q H3', primary: true, x: 0, y: 0, width: 1920, height: 1080, taskbar: true },
    { key: 'DISPLAY#DHI0866#2', number: 2, name: 'LM22-B201SW', primary: false, x: 1920, y: 0, width: 1920, height: 1080, taskbar: query.get('taskbar') !== '0' },
  ],
  options: asTheBackend(WIDGET_DEFAULTS),
  optionsError: null,
};

/** `&icloud=1`: signed in. Any password and any code will do. */
const icloud = { available: true, account: query.has('icloud') ? 'ada@example.com' : (null as string | null), on: query.has('icloud'), ended: false };

let programs = ['Discord', 'Google Chrome', 'Visual Studio Code', 'OBS Studio', 'Paint', 'Spotify', 'Steam', 'VLC media player', 'WinRAR', 'Zoom'].map((name, index) => ({
  name, file: `${name.toLowerCase().replaceAll(' ', '')}.exe`, running: index < 3,
}));

export async function mockWallpaper(): Promise<{ image: string | null; color: string | null }> {
  const image = '/widget-preview/wallpaper.jpg';
  const type = (await fetch(image, { method: 'HEAD' })).headers.get('content-type');
  // The dev server answers with the page itself when there is no such file.
  return { image: type?.startsWith('image/') ? image : null, color: null };
}

/** `smooth --render cards` for each kind, size, background and colour of the text, in the same folder. */
async function mockCards(dark: boolean, cards: { kind: string; size: string; style: string; light: boolean }[]): Promise<unknown> {
  const folder = `/widget-preview/${dark ? 'dark' : 'light'}/cards`;
  const known = (await (await fetch(`${folder}/cards.json`)).json()) as Record<string, { file: string }>;
  return cards.map(({ kind, size, style, light }) => {
    const card = known[`${kind}-${size}-${style}-${light ? 'light' : 'dark'}`];
    return card ? { ...card, image: `${folder}/${card.file}` } : null;
  });
}

async function mockRender(dark: boolean): Promise<unknown> {
  const folder = `/widget-preview/${dark ? 'dark' : 'light'}`;
  const layers = (await (await fetch(`${folder}/layers.json`)).json()) as Record<string, { file?: string; sprites?: { file: string }[] }>;
  const files = Object.values(layers).flatMap((layer) => [layer.file, ...(layer.sprites ?? []).map((sprite) => sprite.file)]);
  return { layers, images: Object.fromEntries(files.filter((file) => file !== undefined).map((file) => [file, `${folder}/${file}`])) };
}

export async function mockWidgets(command: string, args?: Record<string, unknown>): Promise<unknown> {
  if (command === 'widgets_programs') {
    return programs;
  }
  // `&firstStart=1` shows what a new installation says.
  if (command === 'widgets_introduce') return query.has('firstStart');
  if (command === 'widgets_windows_apps') {
    return [['mspaint.exe', 'Paint'], ['snippingtool.exe', 'Snipping Tool'], ['photos.exe', 'Photos'], ['winstore.app.exe', 'Microsoft Store'], ['time.exe', 'Clock'], ['msedge.exe', 'Microsoft Edge']].map(([file, name], index) => ({ file, name, running: index < 1 }));
  }
  if (command === 'widgets_forget_program') {
    programs = programs.filter(({ file }) => file !== args?.file);
    return programs;
  }
  if (command === 'widgets_towns') {
    return [{ name: String(args?.name ?? ''), region: 'Example region, Country', lat: 23.7, lon: 90.4 }];
  }
  if (command !== 'widgets_status') await new Promise((resolve) => window.setTimeout(resolve, 400));
  switch (command) {
    case 'widgets_icloud':
      return { ...icloud };
    case 'widgets_icloud_sign_in':
      icloud.account = String(args?.account);
      return 'code';
    case 'widgets_icloud_code':
      if (args?.code === '') return 'code';
      icloud.on = true;
      return 'done';
    case 'widgets_icloud_cancel':
      return undefined;
    case 'widgets_icloud_show':
      icloud.on = args?.on === true;
      break;
    case 'widgets_icloud_sign_out':
      Object.assign(icloud, { account: null, on: false });
      break;
    case 'widgets_render':
      return mockRender(args?.dark === true);
    case 'widgets_cards':
      return mockCards(args?.dark === true, args?.cards as Parameters<typeof mockCards>[1]);
    case 'widgets_choose_picture':
      return 'C:\\Pictures\\Lighthouse.jpg';
    case 'widgets_choose_loader':
      return { path: 'C:\\Program Files\\Vivaldi\\Application\\vivaldi.exe', follows: true };
    case 'widgets_arrange':
    case 'widgets_try_island':
      return undefined;
    case 'widgets_start':
      Object.assign(status, { running: true, trial: args?.trial === true, taskbarHidden: args?.trial !== true });
      if (args?.trial !== true) status.startWithWindows = true;
      break;
    case 'widgets_stop':
      Object.assign(status, { running: false, trial: false, taskbarHidden: false });
      break;
    case 'widgets_configure':
      status.options = asTheBackend({ ...status.options, ...(args?.patch as Partial<WidgetOptions>) } as WidgetOptions);
      break;
    case 'widgets_repair':
      Object.assign(status, { options: asTheBackend(WIDGET_DEFAULTS), optionsError: null });
      break;
    case 'widgets_autostart':
      status.startWithWindows = args?.enabled === true;
      break;
  }
  return { ...status };
}
