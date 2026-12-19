# Compilar e testar

[Início](../README.md) · [Medições](desempenho.md) · [Componentes](../assets/Licencas/)

O aplicativo usa Rust, Win32, Direct2D e DirectWrite. O empacotador inclui a identidade visual, o manifesto e os dados de versão. O código de diagnóstico fica atrás da opção de compilação `checks`. A variante pública usa os mesmos fontes da Alpha 10 testada localmente. A compilação pública substitui os caminhos locais nas mensagens internas.

## Pré-requisitos

Use um computador Windows x64 e [Rust com Cargo](https://www.rust-lang.org/tools/install). A compilação local usou a ferramenta GNU para Windows x64. O comando abaixo escolhe esse destino só para as chamadas que o especificam.

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
cargo +stable-x86_64-pc-windows-gnu test --release --locked --bin orbit
cargo +stable-x86_64-pc-windows-gnu build --release --locked --bins
```

## Executável local

Após a compilação, rode o empacotador no PowerShell.

```powershell
.\target\release\package.exe
```

O arquivo sai em `target\release\Orbit-2.0.0-alpha.10.exe`. Nessa variante, a primeira operação de mídia busca os componentes de `assets/Packages.txt` e confere os hashes. O endereço do FFmpeg acompanha a compilação mais recente do fornecedor e pode mudar. Para usar exatamente as versões testadas, siga a opção abaixo.

## Executável com mídia incluída

Baixe o [executável da Alpha 10](https://github.com/Indraa-x/Orbit/releases/tag/v2.0.0-alpha.10), confira o SHA-256 da versão e salve o arquivo na pasta acima do repositório. Em seguida, rode o empacotador a partir da raiz do projeto.

```powershell
.\target\release\package.exe ..\Orbit-2.0.0-alpha.10.exe
```

O empacotador lê os recursos 101, 102 e 103 da cópia de referência como dados e confere o SHA-256 de cada um. A lógica do Orbit vem do binário recém-compilado. Para a origem e os avisos de cada ferramenta de mídia, consulte [componentes](../assets/Licencas/Componentes.txt).

## Verificação

O teste local cobre o índice, a ordenação, entradas Unicode, URLs, formatos, atalhos de edição, regras do assistente, leitura do sistema e inversão das molas. O arquivo `src/checks.rs` contém testes adicionais de integração exclusivos da opção `--features checks`. A distribuição normal exclui essa opção.

Para repetir a integração, compile o binário orbit com `--features checks`, empacote o binário com os componentes, sirva um pequeno vídeo MP4 com áudio como `http://127.0.0.1:19637/sample.mp4` e execute o binário de teste com `--check` a partir de uma pasta vazia. Ele grava capturas, preferências de teste, cópias de mídia e um relatório na pasta de trabalho. O teste lê System32, o inventário de aplicativos e os planos de energia. Os diálogos de instalação, energia e limpeza são cancelados.

### Transições da janela

Os botões do Orbit usam os comandos de janela do Windows. O duplo clique na faixa de título alterna entre o tamanho normal e o maximizado. A janela maximizada respeita a área de trabalho do monitor. A animação de janela acompanha o compositor e as preferências de movimento do Windows e do Orbit.

Para reproduzir o roteiro local, use a versão de diagnóstico com `--features checks` em uma pasta de teste vazia. Execute `orbit.exe --window-cycle`. O teste mantém sua janela oculta pelo compositor, alterna os estados nas abas Otimizar e Apps, registra as medidas em `window.log` e fecha. Acrescente `--capture-chrome` em outra execução para capturar a área do título. Essa opção acrescenta tempo à execução e foi usada separadamente. Os comandos de diagnóstico não estão no executável para uso diário.


### Fluidez dos planos de energia

A janela usa o modo padrão do Direct2D em qualquer resolução. O relógio da interface acompanha o monitor. O Orbit reaproveita a geometria da lente e as áreas de memória do vidro. A imagem que aparece sob a lente continua sendo atualizada. Se o Windows atrasar muito a produção de um quadro, a animação dos planos limita o avanço para preservar o movimento.

Os dois testes a seguir precisam de uma compilação com `--features checks`. Use uma pasta de trabalho vazia em cada execução.

- `--picker` abre e fecha a lista seis vezes, com o cursor simulado sobre Alterar. Requer pelo menos dois planos disponíveis. A rotina grava `picker.csv`, `pace.csv`, `screen.txt` e `optics.txt`. A carga de CPU usada no teste foi externa ao aplicativo.
- `--visual --motion` gera 40 quadros da animação com planos simulados e instantes fixos.


### Reprodução dos ajustes

Em pastas de teste separadas, execute a compilação com a opção checks e os seguintes argumentos.

- --visual --optimize registra as telas, inclusive animação em andamento, várias dimensões, planos com nomes longos e confirmação cancelada.
- --visual --rows compara o destaque dos controles com e sem redesenho parcial. A pasta de saída contém pares de imagens para comparar a 96, 120, 144 e 192 DPI.
- --flow percorre as telas, os atalhos, a lista de planos, os grupos e seleções de temporários simulados, os cartões de apps, a escolha de formato e a rolagem. O gravador de tempos usa o mesmo formato de --pace.

### Reprodução da tela de temporários

Em uma pasta vazia, execute a compilação de testes com `orbit.exe --visual --review`. O teste monta uma lista de exemplo na memória e gera os arquivos PNG. A composição e as seleções das prévias são fictícias. As capturas registram a interface nativa. O roteiro inclui um grupo com arquivos de mesmo nome, janelas de diferentes alturas, a última página parcial, uma verificação sem resultados e o cancelamento da confirmação.

### Reprodução visual

Na compilação de teste com `--features checks`, execute `orbit.exe --visual --all-frames` em uma pasta vazia. O teste gera as capturas das sete telas, uma referência com dados de disco controlados e as sequências das duas barras. Os atalhos de diagnóstico não estão presentes no executável de uso diário. Para calcular a diferença entre duas pastas com sequências PNG correspondentes, use o utilitário Rust do projeto.

```powershell
cargo run --release --locked --bin compare -- --sequence dock PASTA_ORIGINAL PASTA_NOVA
cargo run --release --locked --bin compare -- --sequence category PASTA_ORIGINAL PASTA_NOVA
```

Os arquivos das sequências vão de `dock000.png` a `dock211.png` e de `category000.png` a `category298.png`. A pasta [medicoes](medicoes/) traz as medições e a pasta [previas](previas/) contém as capturas do aplicativo. Os testes também comparam as capturas com e sem a reutilização das duas faixas a 96, 120, 144 e 192 DPI. Os instantes são os mesmos nas duas execuções.

### Ritmo de desenho

O modo de teste `--pace` envia movimentos de ponteiro só à janela do Orbit. Inicie a compilação com `checks` em uma pasta de teste, com a janela oculta. O programa reposiciona a janela fora da tela, percorre as barras e encerra sozinho. Ele grava `pace.csv` com os instantes de início e fim do desenho e as posições das duas cápsulas. O arquivo `screen.txt` informa as dimensões iniciais, a escala e a frequência relatada pelo Windows. Use uma pasta diferente para cada execução. A compilação de distribuição não grava esses arquivos.

```powershell
Start-Process -FilePath "C:\Orbit\teste\orbit.exe" -ArgumentList "--pace" -WindowStyle Hidden -Wait
```

### Teste contínuo da Alpha 10

O executável de diagnóstico aceita `--sweep` e `--sweep --large`. O primeiro percorre o aplicativo em janela padrão. O segundo pede 1920 × 1032. O roteiro aciona os controles da própria janela, simula a fila de mídia sem baixar arquivos e grava `picker.csv`, `pace.csv`, `screen.txt` e `optics.txt`. Use uma pasta vazia por execução e o mesmo procedimento de janela oculta indicado acima. O teste `--visual --badges` compara os 107 ícones com e sem o reaproveitamento dos recortes. Esses comandos só existem com a opção `--features checks`.
