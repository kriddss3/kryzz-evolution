import { summary } from './view.js';

const input = document.querySelector('#qty');
const quote = document.querySelector('#quote');
function render() {
  quote.textContent = summary(input.value, 6, 2800);
}
input.addEventListener('input', render);
render();
