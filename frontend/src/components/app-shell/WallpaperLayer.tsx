import { useEffect, useRef, useState } from 'react';
import { invoke, insideTauri } from '../../lib/bridge';

interface Wallpaper {
  image: string | null;
  color: string | null;
}

/**
 * The painted Acrylic/Glass backdrop: the desktop wallpaper, blurred, laid
 * out at the monitor's size and shifted by the window's position, so it lines
 * up with the real desktop and moves as the window moves, like Mica.
 *
 * The blur is a CSS filter on a static element, so Chromium rasterizes it
 * once; moving the window only changes a transform.
 */
export function WallpaperLayer({ active }: { active: boolean }) {
  const [wallpaper, setWallpaper] = useState<Wallpaper | null>(null);
  const layer = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!active || wallpaper || !insideTauri) return;
    invoke<Wallpaper>('window_wallpaper')
      .then(setWallpaper)
      .catch(() => setWallpaper({ image: null, color: null }));
  }, [active, wallpaper]);

  // Runs once the layer exists (it renders only after the wallpaper loads),
  // then again on every move, resize or DPI change.
  const ready = Boolean(wallpaper?.image || wallpaper?.color);
  useEffect(() => {
    if (!active || !insideTauri || !ready) return;
    let disposed = false;
    const cleanups: (() => void)[] = [];
    void import('@tauri-apps/api/window').then(async ({ currentMonitor, getCurrentWindow }) => {
      const win = getCurrentWindow();
      const place = async () => {
        const [position, monitor, scale] = await Promise.all([win.outerPosition(), currentMonitor(), win.scaleFactor()]);
        const el = layer.current;
        if (disposed || !el || !monitor) return;
        // Everything in CSS pixels: the monitor box, and where the window sits in it.
        el.style.width = `${monitor.size.width / scale}px`;
        el.style.height = `${monitor.size.height / scale}px`;
        el.style.transform = `translate3d(${(monitor.position.x - position.x) / scale}px, ${(monitor.position.y - position.y) / scale}px, 0)`;
      };
      await place();
      const unMoved = await win.onMoved(() => void place());
      const unResized = await win.onResized(() => void place());
      const unScale = await win.onScaleChanged(() => void place());
      cleanups.push(unMoved, unResized, unScale);
      if (disposed) cleanups.forEach((fn) => fn());
    });
    return () => {
      disposed = true;
      cleanups.forEach((fn) => fn());
    };
  }, [active, ready]);

  if (!active || !wallpaper || (!wallpaper.image && !wallpaper.color)) return null;
  return (
    <div className="wallpaper-clip" aria-hidden>
      <div
        ref={layer}
        className="wallpaper-layer"
        // Full window until the first placement measures the monitor.
        style={{
          width: '100vw',
          height: '100vh',
          backgroundColor: wallpaper.color ?? undefined,
          backgroundImage: wallpaper.image ? `url("${wallpaper.image}")` : undefined,
        }}
      />
    </div>
  );
}
