# Guia do Orbit

[Voltar ao início](../README.md) · [Baixar a Alpha 10](https://github.com/Indraa-x/Orbit/releases/tag/v2.0.0-alpha.10)

## Navegação

| Atalho | Tela |
| --- | --- |
| Ctrl + 1 | Início |
| Ctrl + 2 | Espaço |
| Ctrl + 3 | Otimizar |
| Ctrl + 4 | Apps |
| Ctrl + 5 | Downloads |
| Ctrl + K | Assistente local |

Em **Espaço**, selecione um disco ou uma pasta e inicie a análise. Use a seta ao lado de um resultado para abrir o local no Explorador. A análise respeita as permissões de leitura do Windows.

Abra o executável distribuído. Ctrl + 1 a 5 troca de seção. Ctrl + K abre o assistente local. Esc cancela o destaque da barra ou volta ao painel. O catálogo usa WinGet ao instalar. A confirmação exibe os identificadores dos pacotes.

A versão completa inclui yt-dlp, FFmpeg com ffprobe e Deno como programas de terceiros. A primeira operação de mídia extrai os componentes na pasta local do aplicativo depois de verificar os hashes. O assistente local interpreta comandos por regras. Downloads e instalação de programas precisam de acesso às fontes solicitadas.

As preferências e os componentes de mídia continuam em `%LOCALAPPDATA%\Orbit-PC`. As versões que usam essa pasta compartilham os dados. A análise de disco e o histórico da sessão permanecem em memória. A limpeza exige seleção e confirmação e tenta mover os arquivos para a Lixeira, sem recorrer à exclusão permanente.

## Downloads

Clique em **Colar e baixar** para usar o endereço copiado. Para editar o link primeiro, use Ctrl + V na aba Downloads e depois Enter. O botão de pasta muda o destino. A seta ao lado abre a pasta escolhida. Cada item da fila conserva a pasta e a escolha de formato que tinha ao entrar.

- **Automático** reconhece extensões de arquivos diretos. Para outros links, usa o mecanismo de vídeo.
- **Melhor vídeo** pede a melhor combinação de vídeo e áudio disponível.
- Clique em **Até 1080p** para escolher o limite de 480p, 720p, 1080p, 1440p ou 2160p. A resolução selecionada passa a aparecer no botão. O Orbit escolhe entre as opções oferecidas pela fonte. Um arquivo direto sem informação de altura pode manter a resolução original. O app não redimensiona nem amplia o vídeo.
- **MP3** extrai o áudio. **Arquivo** salva a resposta de um endereço direto.
- O progresso é por faixa. Quando a fonte oferece imagem e som separados, cada etapa tem seu próprio indicador. Velocidade, estimativa de tempo e total aparecem quando disponíveis.
- O × cancela a operação atual ou remove um item da fila. Em **Recentes**, clique em um arquivo para localizá-lo no Explorador. Para uma falha, use **Detalhes** ou **Repetir**. A nova tentativa usa a pasta selecionada no momento. **Limpar lista** retira os registros da sessão e preserva os arquivos no disco.

Use o recurso de mídia com conteúdo que você tem permissão para baixar.

## Temporários

Em Otimizar, escolha Verificar. O Orbit lê a pasta de temporários do perfil do Windows. A faixa colorida indica a fração do tamanho total que cada tipo ocupa. A lista começa pelo tipo que ocupa mais espaço e cada grupo ordena seus arquivos por tamanho.

- Clique no círculo para marcar um grupo inteiro. O traço indica seleção parcial.
- Clique no nome do grupo para revisar cinco arquivos por página. A linha marca ou desmarca um arquivo. A seta à direita localiza o arquivo no Explorador.
- As setas esquerda e direita mudam de página. Home e End levam à primeira e última. Esc retorna aos grupos.
- Selecionar grupo inclui todas as páginas desse grupo. Selecionar tudo inclui todos os resultados. O total no rodapé considera também os outros grupos. O × ao lado do tamanho limpa toda a seleção. Atualizar inicia uma nova verificação sem marcações.

Confira o resumo antes de mover arquivos para a Lixeira. A idade e a extensão não garantem que o arquivo possa ser removido sem afetar outros programas. O Orbit volta a conferir local, atributos, tamanho e horário de modificação. Arquivos em uso ou alterados podem permanecer no local. O tamanho indicado é a soma dos arquivos e pode diferir do espaço efetivamente recuperado.

## Plano de energia e ajustes

Em Otimizar, o ponto verde identifica o plano atual. Clique em **Alterar** para exibir os planos que o Windows disponibiliza. Clique no plano desejado, confira os dois nomes e confirme. Esc fecha a confirmação ou a lista. **Desfazer** permite voltar ao plano anterior na mesma sessão após outra confirmação. Se o Windows disponibilizar um único plano, o cartão oferece acesso direto aos ajustes do sistema.

Consultar e ativar planos são operações em segundo plano. Antes de trocar, o Orbit verifica se o plano ativo continua sendo o mesmo e se o destino ainda existe. Depois, consulta o Windows de novo. Ao voltar de outra janela, a aba atualiza a lista. Em Ajustes do Windows, a linha inteira abre o atalho do sistema. A disposição muda para duas colunas em janelas baixas.
