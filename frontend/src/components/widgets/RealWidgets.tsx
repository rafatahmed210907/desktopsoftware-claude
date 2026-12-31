import type { CSSProperties, ReactNode } from 'react';
import type { WidgetOptions } from '../../types/widgets';
import { formOf } from './forms';
import { css, homeBands, iconsOf, islandLayer, u } from './rendering';
import type { Layer, Rendering } from './rendering';

interface CropProps {
  image: string | undefined;
  /** Size of the whole picture, and the part of it to show. */
  size: [number, number];
  part?: [x: number, y: number, width: number, height: number];
  /** So much further to the right. */
  apart?: number;
}

function Crop({ image, size, part = [0, 0, ...size], apart = 0 }: CropProps) {
  const [x, y, width, height] = part;
  return (
    <div
      style={{
        flexShrink: 0, marginLeft: apart ? u(apart) : undefined, width: u(width), height: u(height),
        backgroundImage: image && `url("${image}")`, backgroundRepeat: 'no-repeat',
        backgroundSize: `${u(size[0])} ${u(size[1])}`, backgroundPosition: `${u(-x)} ${u(-y)}`,
      }}
    />
  );
}

/** Glass in the exact colours the widgets use for this theme and accent. */
export function RealGlass({ rendering, options, radius, style, children }: { rendering: Rendering; options: WidgetOptions; radius: number; style?: CSSProperties; children: ReactNode }) {
  const { top, bottom, rim, text } = rendering.layers.palette;
  const solid = options.glass === 'solid';
  // White text is on dark glass. White glass needs more body than black (shapes/color.rs).
  const dark = text[0] > 0.5;
  const strength = dark ? options.tint : 1 - (1 - options.tint) * 0.62;
  const tint = (colour: typeof top, more: number) => css([colour[0], colour[1], colour[2], solid ? 1 : Math.min(0.97, strength + more)]);
  const shade = options.shadow ? options.shadowStrength * (dark ? 0.55 : 0.3) : 0;
  return (
    <div
      style={{
        background: `linear-gradient(${tint(top, 0)}, ${tint(bottom, dark ? 0.08 : 0.06)})`,
        backdropFilter: solid ? undefined : `blur(${u(36)}) saturate(1.3)`,
        border: `1px solid ${css(rim)}`,
        borderRadius: u(radius),
        boxShadow: shade > 0 ? `0 ${u(6)} ${u(30)} rgb(0 0 0 / ${Math.min(1, shade).toFixed(2)})` : undefined,
        overflow: 'hidden',
        ...style,
      }}
    >
      {children}
    </div>
  );
}

function sizeOf(layer: Layer): [number, number] {
  return [layer.at[2], layer.at[3]];
}

function HomePanel({ rendering, options }: { rendering: Rendering; options: WidgetOptions }) {
  const parts = homeBands(rendering.layers, options);
  if (!parts) return null;
  const { text, dim } = rendering.layers.palette;
  const strip = parts.tabs && (
    <div key="tabs" style={{ display: 'flex', margin: `0 ${u(18)}`, height: u(36), padding: u(3), borderRadius: u(14), background: css([...text.slice(0, 3), 0.09] as typeof text), fontSize: u(13), fontWeight: 600 }}>
      {parts.tabs.labels.map((label, index) => (
        <span key={label} style={{ flex: 1, display: 'grid', placeItems: 'center', borderRadius: u(11), color: css(index === 0 ? text : dim), background: index === 0 ? css([...text.slice(0, 3), 0.16] as typeof text) : undefined }}>
          {label}
        </span>
      ))}
    </div>
  );
  const bands = parts.bands.map((band) => {
    const layer = rendering.layers[band.view];
    if (!layer) return null;
    const [width, height] = sizeOf(layer);
    return <Crop key={`${band.view}-${band.y}`} image={rendering.images[layer.file]} size={[width, height]} part={[0, band.y, width, band.height]} />;
  });
  if (parts.tabs && strip) bands.splice(parts.tabs.at, 0, strip);
  // The calendar brings the panel's bottom edge with it.
  return <div style={{ paddingBottom: options.calendar ? 0 : u(12) }}>{bands}</div>;
}

/** One painted panel on its glass. */
export function RealPanel({ rendering, options, name }: { rendering: Rendering; options: WidgetOptions; name: string }) {
  const layer = rendering.layers[name];
  if (!layer) return null;
  return (
    <RealGlass rendering={rendering} options={options} radius={layer.radius} style={{ width: u(layer.at[2]), flexShrink: 0 }}>
      {name === 'home' ? <HomePanel rendering={rendering} options={options} /> : <Crop image={rendering.images[layer.file]} size={sizeOf(layer)} />}
    </RealGlass>
  );
}

/** What is inside an island of the bar. Apps are placed one by one, for their size. */
export function IslandPicture({ rendering, options, id }: { rendering: Rendering; options: WidgetOptions; id: string }) {
  const layer = islandLayer(rendering, id);
  if (!layer) return null;
  const { padding, spacing } = formOf(options.forms, id);
  if (id !== 'apps') {
    // Cut where there is room between two things, and moved apart there.
    const cuts = layer.cuts ?? [];
    const [width, height] = sizeOf(layer);
    const ends = [...cuts.map(([x]) => x), width];
    return (
      <div style={{ display: 'flex', padding: padding > 0 ? `0 ${u(padding)}` : undefined, margin: padding < 0 ? `0 ${u(padding)}` : undefined }}>
        {ends.map((end, index) => {
          const from = index === 0 ? 0 : ends[index - 1]!;
          return <Crop key={from} image={rendering.images[layer.file]} size={[width, height]} part={[from, 0, end - from, height]} apart={index === 0 ? 0 : spacing * cuts[index - 1]![1]} />;
        })}
      </div>
    );
  }
  // Each icon stands in the middle of a place of 42.
  const free = 42 - options.iconSize;
  return (
    <div style={{ display: 'flex', alignItems: 'center', height: u(layer.at[3]), gap: u(Math.max(0, free + spacing)), padding: `0 ${u(5 + free / 2 + padding)}` }}>
      {iconsOf(layer).map((icon) => (
        <img key={icon.key} src={rendering.images[icon.file]} alt="" draggable={false} style={{ width: u(options.iconSize), height: u(options.iconSize) }} />
      ))}
    </div>
  );
}
