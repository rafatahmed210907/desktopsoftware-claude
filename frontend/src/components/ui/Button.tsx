import { Loader2 } from 'lucide-react';
import type { ButtonHTMLAttributes, ComponentType, ReactNode } from 'react';
import { forwardRef } from 'react';
import { cn } from '../../lib/cn';

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger';
type IconType = ComponentType<{ size?: number; className?: string; 'aria-hidden'?: boolean }>;

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: 'sm' | 'md' | 'lg';
  icon?: IconType;
  /** Trailing icon, e.g. a chevron on "Explore >". */
  trailingIcon?: IconType;
  loading?: boolean;
  children?: ReactNode;
}

/** Pill button. Destructive actions use `danger` and must confirm first. */
export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = 'secondary', size = 'md', icon: Icon, trailingIcon: Trailing, loading = false, className, children, disabled, type, ...rest },
  ref,
) {
  const iconSize = size === 'sm' ? 13 : size === 'lg' ? 16 : 14;
  return (
    <button
      ref={ref}
      type={type ?? 'button'}
      disabled={disabled === true || loading}
      aria-busy={loading || undefined}
      className={cn('btn', `btn-${variant}`, size === 'sm' && 'btn-sm', size === 'lg' && 'btn-lg', className)}
      {...rest}
    >
      {loading ? (
        <Loader2 size={iconSize} className="animate-spin-slow" aria-hidden />
      ) : (
        Icon && <Icon size={iconSize} aria-hidden />
      )}
      {children}
      {Trailing && <Trailing size={iconSize} aria-hidden />}
    </button>
  );
});

export interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon: IconType;
  /** Required: icon-only buttons need an accessible name. Shown as tooltip. */
  label: string;
  size?: number;
  active?: boolean;
}

export const IconButton = forwardRef<HTMLButtonElement, IconButtonProps>(function IconButton(
  { icon: Icon, label, size = 16, active = false, className, type, ...rest },
  ref,
) {
  return (
    <button
      ref={ref}
      type={type ?? 'button'}
      aria-label={label}
      title={label}
      aria-pressed={active || undefined}
      className={cn('icon-btn', active && 'bg-[var(--hover)] text-text', className)}
      {...rest}
    >
      <Icon size={size} aria-hidden />
    </button>
  );
});
