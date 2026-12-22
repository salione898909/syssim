const vscode = require('vscode');
const {LanguageClient, TransportKind} = require('vscode-languageclient/node');
let client;
exports.activate = async () => {
  const command = vscode.workspace.getConfiguration('syssim').get('executable', 'syssim');
  client = new LanguageClient('syssim', 'SysSim',
    {command, args: ['lsp'], transport: TransportKind.stdio},
    {documentSelector: [{scheme:'file', language:'syssim'}]});
  await client.start();
};
exports.deactivate = () => client?.stop();
