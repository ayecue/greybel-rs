import './setup.css';

import { render } from 'preact';

import { PageChannel } from './page-channel';
import { SetupPage } from './setup-page';

const root = document.getElementById('setup')!;

root.replaceChildren();
render(<SetupPage channel={new PageChannel()} />, root);
