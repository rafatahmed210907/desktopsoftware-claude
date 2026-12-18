import { ArrowRight, Hammer } from 'lucide-react';
import { useUiStore } from '../../stores/uiStore';
import { Button } from '../ui/Button';
import { EmptyState } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import type { RouteDef } from './routes';
import { routeFor } from './routes';

/** Preview state for pages still being built: what's coming, and where to go meanwhile. */
export function ComingSoon({ route }: { route: RouteDef }) {
  const navigate = useUiStore((s) => s.navigate);
  const meanwhile = route.meanwhile ? routeFor(route.meanwhile) : null;
  return (
    <GlassCard>
      <EmptyState
        icon={Hammer}
        title={`${route.label} is on its way`}
        description={route.soon}
        action={
          meanwhile && (
            <Button variant="secondary" trailingIcon={ArrowRight} onClick={() => navigate(meanwhile.id)}>
              Use {meanwhile.label} for now
            </Button>
          )
        }
      />
    </GlassCard>
  );
}
