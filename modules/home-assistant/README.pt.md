# Home Assistant

[Français](README.md) · [English](README.en.md) · [Español](README.es.md) · [Italiano](README.it.md) · **Português**

Luzes, sensores, aquecimento, fechaduras e outros aparelhos do seu [Home Assistant](https://www.home-assistant.io), na tela e por voz.

## O que você pode dizer

- “Acenda a lâmpada da sala.”
- “Deixe a sala azul.”
- “Qual é a temperatura no quarto?”

## Conectar o Home Assistant

1. No seu perfil do Home Assistant, página Segurança, crie um token de acesso de longa duração.
2. Cole-o em **Token de acesso de longa duração**, com o **Endereço do Home Assistant**.
3. Escolha suas entidades, por exemplo `light.*, climate.sala`.

## Configurações

- **Entidades visíveis:** mostradas e lidas pelo assistente, sem botões.
- **Entidades controláveis:** mostradas com seus botões e controladas pelo assistente.
- **Entidades sempre mostradas:** as da página de repouso. Vazio, mostra as cenas, os scripts e os 40 primeiros aparelhos.

Albert reconhece uma entidade pelo nome, pelos apelidos, pelo nome do dispositivo ou pelo cômodo, como o Home Assistant os conhece. Adicione um apelido no Home Assistant, nas configurações da entidade, para chamá-la de outro jeito.

## Segurança

Fechaduras, alarmes, garagens e cenas exigem um toque na tela: o assistente sozinho não pode acioná-los. As cenas podem ser liberadas nas configurações.

## Seus dados

O módulo só acessa o endereço do seu Home Assistant.
