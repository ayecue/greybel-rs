import '@vscode/codicons/dist/codicon.css';
import './theme.css';
import '../../setup/webview/setup.css';
import './control-center.css';

import { render } from 'preact';

import { ControlCenterChannel } from './channel';
import { ControlCenterPage } from './control-center-page';

const root = document.getElementById('control-center')!;

root.replaceChildren();
render(<ControlCenterPage channel={new ControlCenterChannel()} />, root);
