fn main() {
    #[cfg(windows)]
    {
        // Vollständige Versionsinfos + Manifest: unsignierte exe ohne diese Angaben
        // stufen Virenscanner (v. a. Defenders ML-Erkennung) eher als verdächtig ein.
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "Allet wat man brocht")
            .set("FileDescription", "Allet wat man brocht – Game-Launcher")
            .set("CompanyName", "Nicolaj Webdesign")
            .set("LegalCopyright", "© 2026 Nicolaj Webdesign")
            .set("InternalName", "nicolaj-launcher")
            .set("OriginalFilename", "Allet wat man brocht.exe")
            .set("Comments", "https://nicolaj-webdesign.de")
            .set_language(0x0407)
            .set_manifest(MANIFEST);
        if let Err(e) = res.compile() {
            println!("cargo:warning=resources not embedded: {e}");
        }
    }
}

#[cfg(windows)]
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="NicolajWebdesign.AlletWatManBrocht" version="2.0.0.0" processorArchitecture="amd64"/>
  <description>Allet wat man brocht</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;
