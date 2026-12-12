//! Clipboard backend for WaOS, through `wasdk::clipboard` and `wasdk::data_transfer`.
//!
//! Plain text (`text/plain`) is carried for now; images, HTML and file lists
//! are left out. Each read and write is checked against the user's clipboard
//! switches for the app, and every call waits on the app's thread until the
//! clipboard answers.

use crate::common::Error;
#[cfg(feature = "image-data")]
use crate::common::ImageData;
use std::{
	borrow::Cow,
	path::{Path, PathBuf},
};
use wasdk::{
	clipboard::{self, CopyOptions},
	data_transfer::{DataDraft, TransferError},
};

const PLAIN_TEXT: &str = "text/plain";

pub(crate) struct Clipboard;

impl Clipboard {
	pub(crate) fn new() -> Result<Clipboard, Error> {
		Ok(Clipboard)
	}
}

pub(crate) struct Get<'clipboard> {
	_clipboard: &'clipboard Clipboard,
}

impl<'clipboard> Get<'clipboard> {
	pub(crate) fn new(clipboard: &'clipboard mut Clipboard) -> Self {
		Self { _clipboard: clipboard }
	}

	pub(crate) fn text(self) -> Result<String, Error> {
		let bytes = wasdk::block_on(async move {
			let item = clipboard::items()
				.await
				.into_iter()
				.find(|item| item.types().iter().any(|mime| mime == PLAIN_TEXT))
				.ok_or(Error::ContentNotAvailable)?;
			let content = item.read(PLAIN_TEXT.to_owned()).await.map_err(read_error)?;
			Ok(content.collect().await)
		})?;
		Ok(String::from_utf8_lossy(&bytes).into_owned())
	}

	pub(crate) fn html(self) -> Result<String, Error> {
		Err(Error::ContentNotAvailable)
	}

	#[cfg(feature = "image-data")]
	pub(crate) fn image(self) -> Result<ImageData<'static>, Error> {
		Err(Error::ContentNotAvailable)
	}

	pub(crate) fn file_list(self) -> Result<Vec<PathBuf>, Error> {
		Err(Error::ContentNotAvailable)
	}
}

pub(crate) struct Set<'clipboard> {
	_clipboard: &'clipboard mut Clipboard,
}

impl<'clipboard> Set<'clipboard> {
	pub(crate) fn new(clipboard: &'clipboard mut Clipboard) -> Self {
		Self { _clipboard: clipboard }
	}

	pub(crate) fn text(self, data: Cow<'_, str>) -> Result<(), Error> {
		let bytes = data.as_bytes();
		let draft = DataDraft::new();
		draft.add_data(PLAIN_TEXT, bytes);
		let options = CopyOptions::new();
		wasdk::block_on(async move {
			clipboard::write(vec![draft], &options).await.map_err(write_error)
		})
	}

	pub(crate) fn html(self, _html: Cow<'_, str>, _alt: Option<Cow<'_, str>>) -> Result<(), Error> {
		Err(Error::ConversionFailure)
	}

	#[cfg(feature = "image-data")]
	pub(crate) fn image(self, _data: ImageData) -> Result<(), Error> {
		Err(Error::ConversionFailure)
	}

	pub(crate) fn file_list(self, _file_list: &[impl AsRef<Path>]) -> Result<(), Error> {
		Err(Error::ConversionFailure)
	}
}

pub(crate) struct Clear<'clipboard> {
	_clipboard: &'clipboard mut Clipboard,
}

impl<'clipboard> Clear<'clipboard> {
	pub(crate) fn new(clipboard: &'clipboard mut Clipboard) -> Self {
		Self { _clipboard: clipboard }
	}

	pub(crate) fn clear(self) -> Result<(), Error> {
		let options = CopyOptions::new();
		wasdk::block_on(async move { clipboard::write(Vec::new(), &options).await.map_err(write_error) })
	}
}

fn read_error(error: TransferError) -> Error {
	map_error(error, "the user has turned clipboard reading off for this app")
}

fn write_error(error: TransferError) -> Error {
	map_error(error, "the user has turned clipboard writing off for this app")
}

fn map_error(error: TransferError, denied_message: &str) -> Error {
	match error {
		TransferError::Denied => Error::unknown(denied_message),
		TransferError::Changed => Error::ClipboardOccupied,
		TransferError::NotFound => Error::ContentNotAvailable,
		TransferError::Unsupported => Error::ConversionFailure,
		TransferError::Failed(description) => Error::Unknown { description },
	}
}
