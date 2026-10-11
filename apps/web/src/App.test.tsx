import { describe, it, expect } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from './App';
import { WorkspaceProvider } from './state/WorkspaceProvider';
function setup() {
  render(
    <WorkspaceProvider>
      <App />
    </WorkspaceProvider>,
  );
  return userEvent.setup();
}
describe('foundation workspace', () => {
  it('renders all regions and truthful unavailable states', () => {
    setup();
    expect(screen.getByRole('navigation', { name: 'Editor tools' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Video preview' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Timeline' })).toBeInTheDocument();
    expect(screen.getByRole('complementary', { name: 'Properties' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Export video' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Export video' })).toHaveAccessibleDescription(
      'Add media to the timeline before exporting.',
    );
    expect(screen.getByRole('button', { name: 'Play' })).toBeDisabled();
    expect(screen.getByRole('status', { name: 'Save status' })).toHaveTextContent('Not saved');
    expect(screen.getByText('Nothing selected')).toBeInTheDocument();
  });
  it('navigates all tool libraries without fabricating assets or editing controls', async () => {
    const user = setup();
    for (const name of [
      'Audio',
      'Text',
      'Captions',
      'Transitions',
      'Effects',
      'Filters',
      'Media',
    ]) {
      await user.click(screen.getByRole('tab', { name }));
      expect(screen.getByRole('tab', { name })).toHaveAttribute('aria-selected', 'true');
      expect(screen.getByRole('tabpanel', { name })).toBeInTheDocument();
    }
    await waitFor(() => expect(screen.getByRole('button', { name: 'Import media' })).toBeEnabled());
  });
  it('commits a renamed session and cancels an edit with Escape', async () => {
    const user = setup();
    const input = screen.getByRole('textbox', { name: 'Project name' });
    await waitFor(() => expect(input).toBeEnabled());
    await user.clear(input);
    await user.type(input, 'Morning walk{Enter}');
    expect(input).toHaveValue('Morning walk');
    await user.click(input);
    await user.clear(input);
    await user.type(input, 'discard me{Escape}');
    await user.tab();
    expect(input).toHaveValue('Morning walk');
    // jsdom has no IndexedDB. Observe the eventual truthful error rather than
    // assuming these keyboard interactions finish before the autosave debounce.
    await waitFor(() =>
      expect(screen.getByRole('status', { name: 'Save status' })).toHaveTextContent('Save failed'),
    );
  });
  it('supports keyboard tabs, separator resize, and layout reset', async () => {
    const user = setup();
    const media = screen.getByRole('tab', { name: 'Media' });
    media.focus();
    await user.keyboard('{ArrowDown}');
    expect(screen.getByRole('tab', { name: 'Audio' })).toHaveFocus();
    await user.keyboard('{End}');
    expect(screen.getByRole('tab', { name: 'Filters' })).toHaveFocus();
    const separator = screen.getByRole('separator', { name: 'Resize media panel' });
    separator.focus();
    await user.keyboard('{ArrowRight}');
    expect(separator).toHaveAttribute('aria-valuenow', '268');
    await user.click(screen.getByRole('button', { name: 'Reset layout' }));
    expect(separator).toHaveAttribute('aria-valuenow', '258');
  });
  it('changes preview geometry and zoom, and toggles properties', async () => {
    const user = setup();
    await waitFor(() =>
      expect(screen.getByRole('combobox', { name: 'Preview aspect ratio' })).toBeEnabled(),
    );
    await user.selectOptions(
      screen.getByRole('combobox', { name: 'Preview aspect ratio' }),
      '9:16',
    );
    expect(screen.getByTestId('preview-frame')).toHaveClass('ratio-9-16');
    await user.selectOptions(screen.getByRole('combobox', { name: 'Preview size' }), '50');
    expect(screen.getByTestId('preview-frame')).toHaveClass('scale-50');
    await user.click(screen.getByRole('button', { name: 'Zoom in timeline' }));
    expect(screen.getByRole('slider', { name: 'Timeline zoom' })).toHaveValue('110');
    await user.click(screen.getByRole('button', { name: 'Toggle properties panel' }));
    expect(screen.queryByRole('complementary', { name: 'Properties' })).not.toBeInTheDocument();
  });
});
