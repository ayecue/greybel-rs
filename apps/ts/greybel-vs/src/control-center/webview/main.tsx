import '@vscode/codicons/dist/codicon.css';
import './theme.css';
import '../../setup/webview/style.css';
import './style.css';

import { render } from 'preact';

import { ControlCenterChannel } from './channel';
import { ControlCenterPage } from './page';

const root = document.getElementById('control-center')!;

root.replaceChildren();
render(<ControlCenterPage channel={new ControlCenterChannel()} />, root);
