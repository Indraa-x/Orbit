# Orbit 2.0.0 Alpha 10 para Windows x64

## Resultado

Na soma dos trechos de movimento, os intervalos acima de 20 ms passaram de **19 em 2074** na Alpha 9 para **7 em 2080** na Alpha 10. Os principais ganhos apareceram no catálogo e na troca de abas. A duração das animações e as curvas de movimento foram preservadas. Nem todos os cenários melhoraram. Em Downloads na janela grande o maior intervalo subiu de 18,98 para 23,22 ms. Na barra inferior os tempos de desenho aumentaram levemente, com todos os intervalos abaixo de 17 ms.

## Comparação quadro a quadro

As colunas mostram **Alpha 9 → Alpha 10**. Tempos em milissegundos. O p95 é o valor até o qual ficam cerca de 95% das amostras. Desenho mede o tempo de renderização no Orbit. Intervalo mede o tempo entre dois envios de quadro consecutivos. São medidas diferentes.

### 1920 × 1032

CPU média do sistema de 12,68% na Alpha 9 e 17,04% na Alpha 10.

| Trecho | Quadros | Desenho p95 | Intervalo p95 | Pior intervalo | Acima de 20 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Abas rápidas | 211 → 213 | 6,03 → 3,36 | 15,42 → 15,20 | 36,45 → 20,78 | 7 → 1 |
| Rolagem | 160 → 163 | 15,13 → 7,60 | 16,12 → 14,56 | 17,20 → 15,22 | 0 → 0 |
| Categorias | 138 → 138 | 8,99 → 4,35 | 15,17 → 14,11 | 22,21 → 17,54 | 2 → 0 |
| Energia | 159 → 159 | 3,80 → 4,31 | 14,04 → 14,26 | 14,85 → 14,88 | 0 → 0 |
| Downloads | 195 → 195 | 9,19 → 10,07 | 15,24 → 15,65 | 18,98 → 23,22 | 0 → 1 |
| Barra inferior | 147 → 147 | 4,97 → 6,21 | 14,22 → 14,77 | 16,01 → 16,66 | 0 → 0 |

### 1160 × 780

CPU média do sistema de 8,59% na Alpha 9 e 10,90% na Alpha 10.

| Trecho | Quadros | Desenho p95 | Intervalo p95 | Pior intervalo | Acima de 20 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Logo | 66 → 66 | 2,44 → 3,29 | 13,77 → 15,98 | 27,46 → 17,31 | 1 → 0 |
| Abas rápidas | 212 → 213 | 4,98 → 3,14 | 16,23 → 14,83 | 31,35 → 20,21 | 6 → 2 |
| Rolagem | 160 → 160 | 11,88 → 7,88 | 15,69 → 15,37 | 18,97 → 20,56 | 0 → 2 |
| Categorias | 138 → 138 | 9,94 → 8,45 | 14,93 → 15,19 | 31,75 → 17,64 | 3 → 0 |
| Energia | 159 → 159 | 8,32 → 6,86 | 15,24 → 14,60 | 17,45 → 20,60 | 0 → 1 |
| Downloads | 195 → 195 | 9,87 → 7,49 | 14,56 → 15,08 | 18,40 → 18,91 | 0 → 0 |
| Barra inferior | 147 → 147 | 3,94 → 5,31 | 13,87 → 14,31 | 15,02 → 15,57 | 0 → 0 |


## Como foi medido

- Compilações de diagnóstico otimizadas em Rust com o mesmo roteiro em janela Win32 fora da tela, em 100% de escala. O Windows informou 75 Hz, cerca de 13,33 ms por atualização. O corte de 20 ms equivale a uma vez e meia esse intervalo.
- Cada par usa uma execução por versão. Na janela grande a versão nova foi medida primeiro. Na menor, a antiga foi medida primeiro. A ordem alternada reduz a influência da carga da máquina. As tabelas usam as duas últimas comparações completas da versão final. Testes intermediários de desenvolvimento tiveram tempos variáveis, inclusive esperas longas na leitura gráfica.
- O teste faz 16 trocas rápidas de aba a cada 160 ms, 25 movimentos de roda com inversão de sentido, dez trocas de categoria e oito alternâncias do seletor de energia. A etapa de Downloads simula uma transferência ativa, um item em espera e sete registros anteriores durante trocas de formato e movimentos do ponteiro na barra.
- A janela grande é redimensionada ao entrar no teste e isso cancela a abertura. Por isso a animação do logo só entra na comparação da janela menor. Cada trecho inclui o fim do movimento e exclui a espera até o próximo comando. Os limites exatos e o cálculo estão em `medicoes/aggregate10.py`. Para reproduzir as tabelas com os registros incluídos, entre em `medicoes` e execute `python aggregate10.py CD`.
- O relógio mede o envio pelo processo até o retorno de EndDraw. O teste não mede a apresentação física do monitor, o atraso do compositor ou a latência do mouse. A carga do sistema, a resolução, a escala e o driver influenciam o resultado. O Orbit não promete um mínimo de FPS.

## Planos de energia sob carga

O Windows registrou CPU média de **100,00%** durante o trecho medido. Cada execução fez seis aberturas e seis fechamentos, sem ativar um plano. A carga de teste teve prioridade baixa e duração limitada. A janela usou 1160 × 780. Foram contados os intervalos entre o início de cada movimento e o primeiro quadro no destino.

| Movimento | Intervalos | p95 | Máximo | Acima de 20 ms |
| --- | ---: | ---: | ---: | ---: |
| Abrir | 118 | 16,43 ms | 43,22 ms | 1 |
| Fechar | 96 | 14,85 ms | 16,28 ms | 0 |
| Abrir na repetição | 120 | 16,23 ms | 27,57 ms | 1 |
| Fechar na repetição | 96 | 14,21 ms | 14,82 ms | 0 |

A repetição registrou média de 100,00% de CPU. Somando os dois testes finais de energia, 2 dos 430 intervalos passaram de 20 ms, ambos ao abrir. O maior pico foi de 43,22 ms. A carga sintética de baixa prioridade não representa todas as situações de uso intenso.

## Alterações no desenho

- O Orbit prepara o vidro, a lente e o painel em quadros diferentes enquanto o logo ainda cobre a janela.
- O Direct2D usa uma imagem de leitura de 244 × 35 pixels quando o dispositivo permite. A leitura por GDI continua disponível em caso de incompatibilidade. O teste compara o desfoque vetorizado com a referência, canal por canal.
- A grade reaproveita o recorte dos ícones coloridos e prepara a posição final em pequenos lotes. A imagem de movimento usa interpolação linear e o desenho vetorial permanece disponível para os botões pressionados e posições incompatíveis.
- Duas superfícies podem ser reutilizadas durante trocas seguidas de abas. O Orbit solta as reservas depois da sequência ou na mudança de tamanho e recria recursos quando muda o DPI. Isso troca uma pequena reserva temporária de memória por menos recriações no meio da animação.
- A fila de eventos cede tempo ao desenho mesmo em rajadas de entrada. A roda aproveita o deslocamento já percorrido antes de receber outro impulso. O cache de texto descarta uma entrada por vez.

## Verificações

- Os 40 quadros de referência do seletor de energia coincidiram com a Alpha 9. Os 12 pares de desenho completo e parcial coincidiram entre si nas quatro escalas testadas.
- Os arquivos originais dos 107 ícones, do logo e do ícone do programa foram verificados byte a byte. A rasterização em posições fracionárias tem pequenas variações. O registro abaixo traz a média da diferença absoluta por canal da imagem de teste inteira e o maior desvio em uma escala de 0 a 255.
- A verificação de janela percorreu maximizar, minimizar e restaurar dentro do próprio Orbit. O teste foi feito em janela oculta e mede o retorno do aplicativo.
- Passaram 22 testes Rust e a integração com nove operações de mídia por servidor local. A integração cancelou os diálogos de instalação, limpeza e mudança de energia. Os testes de mídia não dependem de um serviço de vídeo externo.

```text
96 DPI / 107 badges / mean 0.00035 peak 6
120 DPI / 107 badges / mean 0.01252 peak 38
144 DPI / 107 badges / mean 0.00117 peak 7
192 DPI / 107 badges / mean 0.00042 peak 8
```

## Reprodução

A [pasta de medições](medicoes/) contém as amostras dos dois tamanhos de janela e dos dois testes sob carga. A versão pública foi recompilada para substituir referências à pasta de trabalho por caminhos neutros. As medições se referem à compilação de diagnóstico da Alpha 10 e os testes unitários foram repetidos para a publicação.

[Voltar ao início](../README.md) · [Como compilar](desenvolvimento.md)
