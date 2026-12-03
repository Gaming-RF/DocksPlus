// Island Downloads tab: recent downloads by day (the Dock's Downloads card, without the search field).

import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { FolderCard, folderPath } from '../../dock/folder-tile.js';
import { Tab, TabHost } from './tab.js';

export class DownloadsTab implements Tab {
    readonly actor: St.Widget;
    private readonly card: FolderCard;

    constructor(core: CoreClient, host: TabHost) {
        this.card = new FolderCard(core, 'downloads', folderPath('downloads'), () => host.close(), host, false);
        this.actor = this.card.actor;
        this.actor.x_expand = this.actor.y_expand = true;
    }

    destroy(): void {
        this.card.destroy();
    }
}
