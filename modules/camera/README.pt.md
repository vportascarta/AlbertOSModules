# Câmeras

[Français](README.md) · [English](README.en.md) · [Español](README.es.md) · [Italiano](README.it.md) · **Português**

Suas câmeras ONVIF: uma imagem na página de descanso, a imagem ao vivo na página Mídia e um alerta quando algo se move.

## O que você pode dizer

- “Mostre o quintal.”
- “Quais câmeras eu tenho?”
- “Vire a câmera da garagem para a porta.”
- “Quem está na porta?”, “Tem um carro no quintal?”: com um modelo que lê imagens.

## Ver ao vivo

**Mídia > Câmeras**, e toque em uma câmera. **Próximo** passa para a seguinte. O botão da página de descanso e a voz também a abrem.

## Adicionar uma câmera

1. No aplicativo da câmera, ative o **ONVIF** se houver essa opção, e crie uma **conta da câmera**. Numa Tapo: **Configurações avançadas > Conta da câmera**. Não é a sua conta na marca.
2. Na administração, abra **Aplicativos > Câmeras > Suas câmeras** e depois **Adicionar**.
3. Dê um nome, o endereço com a porta ONVIF (`http://192.168.1.49:2020` para uma Tapo, muitas vezes a porta 80 nas outras), a conta e a senha.
4. **Verificar** consulta a câmera e captura uma imagem. Depois, o formulário mostra só o que esta câmera permite.
5. Ajuste e **Salve**. Quatro câmeras no máximo.

Dê à câmera um endereço fixo no roteador: senão, ele pode mudar.

## Configurações

- **Imagem na página de descanso:** com que frequência renovar, ou nenhuma imagem.
- **De onde vem a imagem:** a imagem fixa da câmera, se ela tiver, senão um dos fluxos. O mais leve basta.
- **Fluxo ao vivo:** o que você assiste. De preferência em 1080p ou menos.
- **Me avisar:** os tipos que a câmera anuncia: movimento, pessoa, veículo, intrusão, linha cruzada, câmera coberta, campainha. Nenhum no início. Alguns também precisam ser ativados no aplicativo da câmera.
- **Entre dois alertas, pelo menos:** para não incomodar o tempo todo. Neve e faróis costumam disparar o simples movimento; **Pessoa** é mais confiável.

Cada tipo também se ajusta como uma notificação: mostrada, silenciosa, analisada ou ignorada.

## Se não funcionar

| Mensagem | O que fazer |
| --- | --- |
| A câmera recusa esta conta | Use a conta da câmera, não a da marca |
| Algo diferente de ONVIF | Confira a porta; ative o ONVIF no aplicativo |
| A imagem não vem | Tente fechar outros aplicativos que a estejam assistindo: muitas câmeras aceitam só dois ou três fluxos |
| Nenhum alerta chega | Ative essa detecção no aplicativo da câmera |

## Seus dados

Tudo fica em casa: o módulo só fala com as suas câmeras. Nada é gravado, exceto a última imagem, na memória. O AlbertOS guarda as senhas e não as mostra de novo.
