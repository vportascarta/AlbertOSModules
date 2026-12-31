# Google Maps

[Français](README.md) · [English](README.en.md) · [Español](README.es.md) · [Italiano](README.it.md) · **Português**

Lugares, duração dos trajetos de carro com trânsito e hora de sair para seus trajetos regulares, com o Google Maps.

## O que você pode dizer

- “A farmácia da esquina está aberta?”
- “Quanto tempo leva para chegar ao aeroporto?”
- “Adicione um trajeto Trabalho até a rua Principal, 100, chegada às 9 nos dias úteis.”
- “Remova o trajeto Trabalho.”

## Obter uma chave do Google Maps

O Google pede uma conta de faturamento, mesmo que você fique dentro das chamadas gratuitas.

1. Crie um projeto no [Google Cloud](https://console.cloud.google.com/projectselector2/home/dashboard).
2. Vincule-o a uma [conta de faturamento](https://console.cloud.google.com/project/_/billing).
3. Na [lista de serviços](https://console.cloud.google.com/project/_/google/maps-apis/api-list), ative **Places API (New)**, **Routes API** e **Maps Static API**.
4. Na página de [chaves](https://console.cloud.google.com/projectselector/google/maps-apis/credentials), crie uma chave de API e limite-a a esses três serviços.
5. Na página de [cotas](https://console.cloud.google.com/project/_/google/maps-apis/quotas), defina um limite por dia para cada serviço, como na tabela.

| Serviço | Chamadas por dia |
| --- | --- |
| Places API (New), text search | 32 |
| Routes API, Compute Routes | 160 |
| Maps Static API | 320 |

Para a Maps Static API, ajuste as duas linhas “por dia”, com e sem assinatura. Ao atingir o limite, o Google recusa as chamadas até o dia seguinte. Um alerta de orçamento não interrompe os gastos.

## Configurações

- **Chave do Google Maps:** a chave que você acabou de criar.
- **Folga:** o tempo a mais além do trajeto, para sair e estacionar.

O endereço de casa é definido uma única vez, em **Configurações > Casa > Localização**. Permita **Exata** ao Google Maps em **Configurações > Aplicativos > Permissões**: seus trajetos partem então da sua casa. Um endereço digitado à mão também serve, com a cidade.

## Seus trajetos regulares

- Adicione-os por voz, ou na administração: **Aplicativos > Google Maps > Trajetos regulares**. A página mostra o lugar encontrado pelo Google antes de salvar.
- O módulo acompanha o trânsito a partir de 90 minutos antes da saída, e toca quando é hora de sair.
- **Estou indo** e **Desta vez não** param os avisos desse trajeto no dia.
- As notificações **Hora de sair** e **Trânsito incomum** são ajustadas à parte. A segunda é silenciosa no início.
- Dez trajetos no máximo.

## Seus dados

O Google recebe o endereço de casa, os lugares que você busca e os dos seus trajetos. Os trajetos ficam no dispositivo.
