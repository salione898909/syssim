"""Offline OPC package from the bundled extension. No marketplace publication."""
import json,zipfile
from pathlib import Path
def build(dest):
    ext=Path('editors/vscode')
    meta=json.loads((ext/'package.json').read_text())
    manifest=f'''<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
<Metadata><Identity Language="en-US" Id="{meta['name']}" Version="{meta['version']}" Publisher="{meta['publisher']}"/>
<DisplayName>SysSim</DisplayName><Description>{meta['description']}</Description>
<Categories>Programming Languages,Linters,Formatters</Categories>
<Properties><Property Id="Microsoft.VisualStudio.Code.Engine" Value="{meta['engines']['vscode']}"/>
<Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="workspace"/></Properties></Metadata>
<Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation><Dependencies/>
<Assets><Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
<Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true"/></Assets></PackageManifest>'''
    types='<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'+''.join(f'<Default Extension="{k}" ContentType="{v}"/>' for k,v in [('vsixmanifest','text/xml'),('js','application/javascript'),('json','application/json'),('md','text/markdown'),('txt','text/plain')])+'</Types>'
    with zipfile.ZipFile(dest,'w',zipfile.ZIP_DEFLATED) as z:
        z.writestr(zipfile.ZipInfo('[Content_Types].xml'),types)
        z.writestr(zipfile.ZipInfo('extension.vsixmanifest'),manifest)
        for p in ['extension.js','package.json','README.md','language-configuration.json','syntaxes/syssim.tmLanguage.json','THIRD_PARTY_NOTICES.txt']:
            z.write(ext/p,'extension/'+p)
        z.write('LICENSE','extension/LICENSE.txt')
if __name__=='__main__':build('syssim.vsix')
