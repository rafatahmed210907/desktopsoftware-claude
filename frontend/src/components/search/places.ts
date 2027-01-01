import type { ViewId } from '../../types/models';
import { SLIDERS } from '../displaycolor/controls';
import { TOOLS } from '../widgets/features';
import { FOUND_SETTINGS } from '../widgets/settings';
import { STORE } from '../../lib/edition';
import { isHere } from '../app-shell/routes';

/** One option on a page. The search opens the page and points at the text that reads like `title`. */
export interface Place {
  title: string;
  view: ViewId;
  /** Other words people may look for. */
  words?: string;
}

const on = (view: ViewId, places: [title: string, words?: string][]): Place[] =>
  places.map(([title, words]) => ({ title, view, ...(words ? { words } : {}) }));

/** Options of Driver Updater. */
const DRIVERS: Place[] = [
  ...on('driverScan', [
    ['This PC', 'hardware overview processor graphics card motherboard scan update outdated missing driver'],
  ]),
  ...on('driverTools', [
    ['Fix no sound', 'audio speaker headphones muted driver'],
    ['Fix network failure', 'internet wifi ethernet dns winsock tcp ip reset proxy firewall rules'],
    ['Repair system files', 'dism sfc scannow restorehealth corrupt damaged windows repair crash'],
    ['Fix device errors', 'problem code unknown device restart'],
    ['Fix bad resolution', 'display monitor screen graphics blurry'],
    ['Clean invalid device data', 'ghost disconnected old devices remove'],
    ['Scan for hardware changes', 'new device usb detect rescan'],
    ['System information', 'export report devices drivers text'],
  ]),
  ...on('driverScan', [['Newer at the maker', 'nvidia geforce amd radeon intel graphics chipset wifi newest driver']]),
  ...on('programs', [
    ['Mouse, keyboard and controller', 'logitech g hub razer synapse corsair icue steelseries redragon atk mchose gamesir 8bitdo software'],
    ['Programs', 'winget update all apps outdated newest version'],
  ]),
  ...on('driverBackup', [['Backups', 'export save restore third-party drivers']]),
  ...on('driverHistory', [['History', 'roll back undo previous driver update']]),
];

/** What Game components can install; the names are those of `core-drivers`. */
export const COMPONENTS: Place[] = on('driverComponents', [
  ['DirectX End-User Runtime', 'd3dx9 d3dcompiler xinput dll missing game'],
  ['Visual C++ 2015-2022 (x64)', 'vcruntime140 msvcp140 dll missing redistributable game'],
  ['Visual C++ 2013 (x64)', 'msvcr120 redistributable'],
  ['Visual C++ 2012 (x64)', 'msvcr110 redistributable'],
  ['Visual C++ 2010 (x64)', 'msvcr100 redistributable'],
  ['Visual C++ 2008 (x64)', 'msvcr90 redistributable'],
  ['Visual C++ 2005 (x64)', 'msvcr80 redistributable'],
  ['.NET Desktop Runtime 8', 'dotnet framework'],
  ['.NET Desktop Runtime 9', 'dotnet framework'],
  ['XNA Framework 4.0', 'indie games terraria'],
  ['OpenAL', 'sound games openal32'],
  ['NVIDIA PhysX', 'physics games'],
  ['Vulkan Runtime', 'graphics games'],
]);

/** Options of the widgets: all of them, from the list their pages are made of. */
const WIDGETS: Place[] = [
  ...on('widgets', [
    ['Taskbar missing?', 'bring back restore windows taskbar gone hidden'],
    ['Reset to default', 'start over all options undo restore original'],
    ['Tray icons and Claude Code', 'own window choose pin device names connect'],
  ]),
  ...FOUND_SETTINGS,
  ...TOOLS.map(({ name, what }): Place => ({ title: name, view: 'widgetInside', words: `quick settings tool button ${what}` })),
];

/** Options of Display colours. */
const COLOURS: Place[] = [
  ...SLIDERS.map(({ title, words }): Place => ({ title, view: 'displayColor', words })),
  ...on('displayColor', [
    ['Presets', 'vivid warm evening cool cinema gaming reading neutral save'],
    ['Hold to compare', 'before after original'],
    ['Reset', 'original colours back restore monitor'],
    ['All monitors', 'every screen same colours'],
  ]),
];

/** Options of the keyboard overlay. */
const KEYS: Place[] = on('keyboard', [
  ['Show the mouse', 'mouse buttons on screen'],
  ['Side buttons', 'mouse button 4 5 back forward thumb'],
  ['Wheel', 'scroll middle click'],
  ['Pressed key', 'colour highlight'],
  ['Press a key to add it', 'add remove keys keyboard layout wasd arrows numpad'],
]);

const ADMIN: [string, string][] = [
  ['Elevation', 'administrator admin uac'],
  ['Always start as administrator', 'admin uac elevated'],
];

/** Options of the app itself. */
const SETTINGS: Place[] = on('settings', [
  ['Color mode', 'dark light theme appearance'],
  ['Window backdrop', 'acrylic mica glass transparent'],
  ['Glass intensity', 'transparency cards blur'],
  ['Motion', 'animations reduce'],
  ['Accent theme', 'colour green blue violet'],
  ['Network unit', 'bits bytes mbps speed'],
  ['Metrics interval', 'refresh rate sampler update speed'],
  ['Start minimized', 'tray quiet launch'],
  ['Close to tray', 'background exit quit'],
  ['Start with Windows', 'autostart sign in boot launch'],
  ['Start the widgets with Windows', 'autostart widgets sign in boot restart come back'],
  ['Desktop notifications', 'toast alerts'],
  ...(STORE ? [] : ADMIN),
  ['Export settings', 'move another pc save file backup tweaks widgets'],
  ['Import settings', 'move another pc open file restore tweaks widgets'],
  ['Credits', 'fursonek smooth raphire thanks license'],
]);

/** What Windows does on the pages for drives and power. */
const CARE: Place[] = [
  ...on('disks', [
    ['Memory test', 'ram diagnostic mdsched faulty memory crash blue screen'],
    ['Memory integrity', 'hvci vbs core isolation virtualization security games'],
    ...(STORE ? [] : ([['Check for errors', 'chkdsk scan repair file system drive'], ['Optimize', 'trim defrag defragment ssd hdd drive']] as [string, string][])),
  ]),
  ...on('power', [
    ...(STORE ? [] : ([['Hibernation', 'hiberfil.sys hibernate fast startup space'], ['Tasks that wake the PC', 'wake timer sleep scheduled turns on by itself night']] as [string, string][])),
    ['Battery health', 'laptop capacity charge cycles wear report'],
  ]),
];

export const PLACES: Place[] = [...DRIVERS, ...CARE, ...COMPONENTS, ...WIDGETS, ...COLOURS, ...KEYS, ...SETTINGS].filter((place) => isHere(place.view));
