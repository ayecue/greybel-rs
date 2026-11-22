use std::fmt::Debug;

use typecast_core::{Codec, ValidatedDecode, ValidatedEncode};

use crate::channel::{
    IncomingExchange, IncomingStream, OutgoingExchange, PendingResponse, Responder, ResponseStream,
    StreamResponder, StreamWriter,
};
use crate::codec::{StreamCodec, ValueCodec};
use crate::definition::ErrorCode;

type TypeMarker<T> = std::marker::PhantomData<fn() -> T>;

#[doc(hidden)]
pub trait Exchange: 'static {
    type Handle;
    type Responder;
    const RESPONDS: bool;
    const STREAMS: bool;
    const STREAMS_RESPONSE: bool;
    const SENT_REFS: u8;
    const RESPONDER_REFS: u8;

    fn reject(responder: Self::Responder, code: ErrorCode);
}

/// The handle and responder of an exchange whose values are in codec `C`.
#[doc(hidden)]
pub trait ExchangeCodec<C: Codec>: Exchange {
    fn create_handle(exchange: Option<OutgoingExchange>) -> Self::Handle;
    fn create_responder(exchange: &IncomingExchange) -> Self::Responder;
}

#[doc(hidden)]
pub struct NoResponse;

#[doc(hidden)]
pub struct ValueResponse<R, F = std::convert::Infallible>(TypeMarker<(R, F)>);

#[doc(hidden)]
pub struct StreamResponse<S, E, I, F = std::convert::Infallible>(TypeMarker<(S, E, I, F)>);

#[doc(hidden)]
pub struct StreamExchange<E, I, X>(TypeMarker<(E, I, X)>);

impl Exchange for NoResponse {
    type Handle = ();
    type Responder = ();

    const RESPONDER_REFS: u8 = 0;
    const RESPONDS: bool = false;
    const SENT_REFS: u8 = 0;
    const STREAMS: bool = false;
    const STREAMS_RESPONSE: bool = false;

    fn reject((): (), _: ErrorCode) {}
}

impl<C: Codec> ExchangeCodec<C> for NoResponse {
    fn create_handle(_: Option<OutgoingExchange>) {}

    fn create_responder(_: &IncomingExchange) {}
}

impl<R: 'static, F: Debug + 'static> Exchange for ValueResponse<R, F> {
    type Handle = PendingResponse<R, F>;
    type Responder = Responder<R, F>;

    const RESPONDER_REFS: u8 = 1;
    const RESPONDS: bool = true;
    const SENT_REFS: u8 = 1;
    const STREAMS: bool = false;
    const STREAMS_RESPONSE: bool = false;

    fn reject(responder: Self::Responder, code: ErrorCode) {
        responder.reject(code);
    }
}

impl<R, F, C: Codec> ExchangeCodec<C> for ValueResponse<R, F>
where
    R: ValidatedEncode<C> + ValidatedDecode<C> + 'static,
    F: ValidatedEncode<C> + ValidatedDecode<C> + Debug + 'static,
{
    fn create_handle(exchange: Option<OutgoingExchange>) -> Self::Handle {
        PendingResponse::new(
            exchange.expect("a message with a response has an id"),
            ValueCodec::of::<C>(),
            ValueCodec::of::<C>(),
        )
    }

    fn create_responder(exchange: &IncomingExchange) -> Self::Responder {
        Responder::new(exchange, ValueCodec::of::<C>(), ValueCodec::of::<C>())
    }
}

impl<S: 'static, E: 'static, I: 'static, F: Debug + 'static> Exchange
    for StreamResponse<S, E, I, F>
{
    type Handle = ResponseStream<S, E, I, F>;
    type Responder = StreamResponder<S, E, I, F>;

    const RESPONDER_REFS: u8 = 2;
    const RESPONDS: bool = true;
    const SENT_REFS: u8 = 1;
    const STREAMS: bool = false;
    const STREAMS_RESPONSE: bool = true;

    fn reject(responder: Self::Responder, code: ErrorCode) {
        responder.reject(code);
    }
}

impl<S, E, I, F, C: Codec> ExchangeCodec<C> for StreamResponse<S, E, I, F>
where
    S: ValidatedEncode<C> + ValidatedDecode<C> + 'static,
    E: ValidatedEncode<C> + ValidatedDecode<C> + 'static,
    I: ValidatedEncode<C> + ValidatedDecode<C> + 'static,
    F: ValidatedEncode<C> + ValidatedDecode<C> + Debug + 'static,
{
    fn create_handle(exchange: Option<OutgoingExchange>) -> Self::Handle {
        ResponseStream::new(
            exchange.expect("a message with a response has an id"),
            StreamCodec::of::<C>(),
        )
    }

    fn create_responder(exchange: &IncomingExchange) -> Self::Responder {
        StreamResponder::new(exchange, StreamCodec::of::<C>())
    }
}

impl<E: 'static, I: 'static, X: Exchange> Exchange for StreamExchange<E, I, X> {
    type Handle = (StreamWriter<E, I>, X::Handle);
    type Responder = (IncomingStream<E, I>, X::Responder);

    const RESPONDER_REFS: u8 = 1 + X::RESPONDER_REFS;
    const RESPONDS: bool = true;
    const SENT_REFS: u8 = 1 + X::SENT_REFS;
    const STREAMS: bool = true;
    const STREAMS_RESPONSE: bool = X::STREAMS_RESPONSE;

    fn reject((_, responder): Self::Responder, code: ErrorCode) {
        X::reject(responder, code);
    }
}

impl<E, I, X, C: Codec> ExchangeCodec<C> for StreamExchange<E, I, X>
where
    E: ValidatedEncode<C> + ValidatedDecode<C> + 'static,
    I: ValidatedEncode<C> + ValidatedDecode<C> + 'static,
    X: ExchangeCodec<C>,
{
    fn create_handle(exchange: Option<OutgoingExchange>) -> Self::Handle {
        let exchange = exchange.expect("a message with a stream has an id");
        let writer = StreamWriter::new(&exchange, ValueCodec::of::<C>(), ValueCodec::of::<C>());

        (writer, X::create_handle(Some(exchange)))
    }

    fn create_responder(exchange: &IncomingExchange) -> Self::Responder {
        (
            IncomingStream::new(exchange, ValueCodec::of::<C>(), ValueCodec::of::<C>()),
            X::create_responder(exchange),
        )
    }
}
