use calloop::{
    LoopHandle,
    signals::{Signal, Signals},
};

use crate::AppResult;
use crate::state::AppState;

pub(crate) fn init_signals(handle: &LoopHandle<'_, AppState>) -> AppResult<()> {
    let signals = Signals::new(&[Signal::SIGINT, Signal::SIGTERM])?;

    handle.insert_source(signals, |event, _, state| {
        println!("Received {:?}, shutting down", event.signal(),);

        state.running = false;
    })?;

    Ok(())
}
