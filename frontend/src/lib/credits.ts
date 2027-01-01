export interface Credit {
  /** The project, or what the person did when there is no project to name. */
  project: string;
  by: string;
  url: `https://github.com/${string}`;
  /** What it does in this app, and our thanks. */
  note: string;
  license?: string;
}

/**
 * The people this app thanks. Each has a line in README.md too, and one in
 * THIRD_PARTY_NOTICES.md if there is a license (the test checks). The notices there
 * can name more: licenses ask for them, whoever is thanked here.
 */
export const CREDITS: Credit[] = [
  {
    project: 'Smooth',
    by: 'fursonek',
    url: 'https://github.com/fursonek/smooth',
    note: 'The widgets and their smooth motion. Thank you, fursonek, for making the source public.',
    license: 'GPL-3.0',
  },
  {
    project: 'RustyFiles',
    by: 'gelenmedya',
    url: 'https://github.com/gelenmedya/rustyfiles',
    note: 'The fast way into the Recycle Bin is adapted from it. Thank you, Özer Güzel (gelenmedya).',
    license: 'MIT',
  },
  {
    project: 'Win11Debloat',
    by: 'Raphire',
    url: 'https://github.com/Raphire/Win11Debloat',
    note: 'The list of tweaks and apps in Debloat is based on it. Thank you, Raphire.',
    license: 'MIT',
  },
  {
    project: 'winget-pkgs',
    by: 'Microsoft',
    url: 'https://github.com/microsoft/winget-pkgs',
    note: 'The list of versions behind Program updates. Thank you to everyone who keeps it current.',
    license: 'MIT',
  },
  {
    project: 'LRCLIB',
    by: 'tranxuanthang',
    url: 'https://github.com/tranxuanthang/lrclib',
    note: 'The free library the lyrics of songs come from, open to everyone and without an account. No code is used. Thank you, tranxuanthang, and everyone who adds lyrics.',
    license: 'MIT',
  },
  {
    project: 'NvAPIWrapper',
    by: 'falahati',
    url: 'https://github.com/falahati/NvAPIWrapper',
    note: 'Display colours reaches NVIDIA digital vibrance and hue with the numbers and layouts documented there. No code is used. Thank you, falahati.',
    license: 'LGPL-3.0',
  },
  {
    project: 'AMD Display Library',
    by: 'AMD (GPUOpen)',
    url: 'https://github.com/GPUOpen-LibrariesAndSDKs/display-library',
    note: 'Display colours reaches AMD saturation and hue as this SDK describes them. Thank you, AMD.',
    license: 'MIT',
  },
  {
    project: 'pyicloud',
    by: 'The PyiCloud Authors',
    url: 'https://github.com/timlaing/pyicloud',
    note: 'The optional iCloud helper of the widgets reads and changes reminders, events and notes with it. Thank you, timlaing and contributors.',
    license: 'MIT',
  },
  {
    project: 'Original idea',
    by: 'phenomenal911',
    url: 'https://github.com/phenomenal911',
    note: 'The concept this app started from. Thank you, phenomenal911.',
  },
];
