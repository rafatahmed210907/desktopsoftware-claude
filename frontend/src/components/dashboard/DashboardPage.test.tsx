import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { DashboardPage } from './DashboardPage';

describe('DashboardPage', () => {
  it('shows a waiting state before the first sample', () => {
    render(<DashboardPage />);
    expect(screen.getByText(/Waiting for the first sample/)).toBeInTheDocument();
  });
});
