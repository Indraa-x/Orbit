<div align="center">
  <img src="assets/Orbit-Clean.png" width="98" alt="Logo do Orbit" />
  <h1>Orbit</h1>
  <p>Descubra o que ocupa espaço e organize seus downloads no Windows e no Android.</p>
  <p>
    <a href="https://github.com/Indraa-x/Orbit/releases/download/mobile-v0.1.0-alpha.1/Orbit-Mobile-0.1.0-alpha.1-arm64-v8a.apk"><img src="docs/baixar-mobile.svg" width="248" alt="Baixar Orbit Mobile para Android 10 ou superior, ARM64, APK de 77 MB" /></a>
    <a href="https://github.com/Indraa-x/Orbit/releases/download/v2.0.0-alpha.10/Orbit-2.0.0-alpha.10.exe"><img src="docs/baixar.svg" width="248" alt="Baixar o Orbit para Windows x64" /></a>
  </p>
  <p>
    <a href="https://github.com/Indraa-x/Orbit/releases"><img alt="Versão mais recente" src="https://img.shields.io/github/v/release/Indraa-x/Orbit?include_prereleases&amp;label=vers%C3%A3o&amp;style=flat&amp;labelColor=252831&amp;color=5298ef" /></a>
    <a href="https://github.com/Indraa-x/Orbit/releases"><img alt="Downloads no GitHub" src="https://img.shields.io/github/downloads/Indraa-x/Orbit/total?label=downloads&amp;style=flat&amp;labelColor=252831&amp;color=329571" /></a>
    <a href="https://github.com/Indraa-x/Orbit/actions/workflows/windows.yml"><img alt="Testes no Windows" src="https://img.shields.io/github/actions/workflow/status/Indraa-x/Orbit/windows.yml?branch=main&amp;label=testes&amp;style=flat&amp;labelColor=252831" /></a>
    <a href="https://github.com/Indraa-x/Orbit/stargazers"><img alt="Estrelas do projeto" src="https://img.shields.io/github/stars/Indraa-x/Orbit?style=flat&amp;label=estrelas&amp;labelColor=252831&amp;color=ac8043" /></a>
  </p>
  <p><a href="#por-dentro-do-orbit">Galeria</a>　·　<a href="#primeiros-passos">Primeiros passos</a>　·　<a href="docs/guia.md">Guia</a>　·　<a href="docs/desenvolvimento.md">Compilação</a></p>
  <a href="docs/previas/inicio.png"><img src="docs/previas/inicio.png" width="100%" alt="Painel do Orbit com espaço disponível, gráficos de CPU e memória e acesso às pastas" /></a>
</div>

## Por dentro do Orbit

Em **Espaço**, escolha um disco ou uma pasta e clique em **Analisar**. Os maiores arquivos aparecem primeiro. A seta ao lado de cada resultado abre a localização dele no Explorador.

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/previas/temporarios.png"><img src="docs/previas/temporarios.png" width="100%" alt="Temporários agrupados por tipo e tamanho" /></a>
      <p><strong>Temporários</strong><br />Revise os arquivos por tipo e escolha quais vão para a Lixeira.</p>
    </td>
    <td width="50%" valign="top">
      <a href="docs/previas/energia.png"><img src="docs/previas/energia.png" width="100%" alt="Seletor de planos de energia do Windows" /></a>
      <p><strong>Energia</strong><br />Consulte os planos do Windows e volte ao anterior se quiser desfazer a troca.</p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/previas/apps.png"><img src="docs/previas/apps.png" width="100%" alt="Catálogo de aplicativos com ícones coloridos e filtro por categoria" /></a>
      <p><strong>Aplicativos</strong><br />Explore 107 apps por categoria e instale os selecionados com o WinGet.</p>
    </td>
    <td valign="top">
      <a href="docs/previas/downloads.png"><img src="docs/previas/downloads.png" width="100%" alt="Fila de downloads com qualidade, progresso e tempo restante" /></a>
      <p><strong>Downloads</strong><br />Cole um link, escolha a pasta e salve o vídeo, o áudio em MP3 ou o arquivo original.</p>
    </td>
  </tr>
</table>

<sub>Capturas da Alpha 10 com dados de demonstração. Clique em uma imagem para ampliá-la.</sub>

## Primeiros passos

1. Baixe o [executável da Alpha 10](https://github.com/Indraa-x/Orbit/releases/download/v2.0.0-alpha.10/Orbit-2.0.0-alpha.10.exe) para **Windows x64** e abra o arquivo. A versão está em testes.
2. Na tela inicial, clique em **Analisar disco** ou escolha uma pasta menor para começar.
3. Use <kbd>Ctrl</kbd> + <kbd>1</kbd> a <kbd>5</kbd> para trocar de aba ou <kbd>Ctrl</kbd> + <kbd>K</kbd> para abrir o assistente local.

O pacote inclui yt-dlp, FFmpeg, ffprobe e Deno. Na primeira operação de mídia, o Orbit verifica e extrai esses componentes em `%LOCALAPPDATA%\Orbit-PC`. A instalação de aplicativos requer o WinGet.

<details>
  <summary>Conferir o download pelo PowerShell</summary>

Na pasta do arquivo baixado, execute o comando abaixo e compare o resultado com o [SHA-256 publicado na versão](https://github.com/Indraa-x/Orbit/releases/download/v2.0.0-alpha.10/SHA256SUMS.txt).

```powershell
Get-FileHash -Algorithm SHA256 .\Orbit-2.0.0-alpha.10.exe
```

</details>

## Desenvolvimento

A interface usa Win32, Direct2D e DirectWrite. O Orbit faz a análise de disco localmente. Para testar o código em Windows x64, instale o Rust e execute `cargo test --release --locked --bin orbit` na raiz do repositório.

[Compilar o Orbit](docs/desenvolvimento.md) · [Medições da Alpha 10](docs/desempenho.md) · [Créditos e licenças dos componentes](assets/Licencas/) · [Relatar um problema](https://github.com/Indraa-x/Orbit/issues/new)
