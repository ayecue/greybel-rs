use duplex_core::{Channel, ChannelOptions, Driver, NextMessage, Responder, Transport};
use text_mesh_core::LineSplitRule;

use crate::protocol::{
    AnsiOutput, LineLimits, Render, Renderer as RendererRole, RendererRouter, RichText,
};

pub struct Renderer<D: Driver> {
    channel: Channel<RendererRole, D>,
}

impl<D: Driver> Renderer<D> {
    #[must_use]
    pub fn new(transport: &Transport<D>) -> Self {
        let channel = Channel::new(transport, ChannelOptions::default());

        RenderHandler.attach(&channel);

        Self { channel }
    }

    pub async fn serve(self) {
        self.channel.close_event().await;
    }
}

struct RenderHandler;

impl RendererRouter for RenderHandler {
    fn handle_render(
        &self,
        message: Render<'static>,
        responder: Responder<AnsiOutput>,
        _next: NextMessage<Render<'static>>,
    ) {
        responder.respond(AnsiOutput {
            texts: message
                .texts
                .iter()
                .map(|rich_text: &RichText| {
                    crate::render_ansi_text(
                        &rich_text.text,
                        rich_text.columns,
                        rich_text
                            .line_limits
                            .as_ref()
                            .map_or(LineSplitRule::Game, LineLimits::split_rule),
                    )
                })
                .collect(),
        });
    }
}
