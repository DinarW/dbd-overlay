/** Shows a value of a slider, also as a text in the output before it. */
export function showSlider(slider, value, text = `${value} %`) {
  slider.value = value;
  const done = (value - slider.min) / (slider.max - slider.min);
  // The middle of the handle stops 10px before each end.
  slider.style.setProperty("--value", `calc(10px + ${done} * (100% - 20px))`);
  slider.previousElementSibling.textContent = text;
}
