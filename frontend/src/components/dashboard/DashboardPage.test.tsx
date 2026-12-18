import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { DashboardPage } from './DashboardPage';

describe('DashboardPage', () => {
  it('shows loading states before the first sample and insights arrive', () => {
    render(<DashboardPage />);
    expect(screen.getByText('Checking your PC…')).toBeInTheDocument();
    // CPU and GPU tiles each wait for the first metrics sample.
    expect(screen.getAllByText(/Waiting for the first sample/)).toHaveLength(2);
    expect(screen.getByRole('meter', { name: 'PC health score' })).not.toHaveAttribute('aria-valuenow');
  });
});
